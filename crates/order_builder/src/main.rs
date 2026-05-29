#![feature(result_flattening, addr_parse_ascii)]
#![feature(lock_value_accessors)]

use anyhow::Context;
use base64::{Engine as _, engine::general_purpose};
use borsh::{BorshDeserialize, BorshSerialize};
use clap::Parser;
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use solana_client::rpc_client::RpcClient;
use solana_pubkey::Pubkey;
use solana_sdk::{
    compute_budget,
    message::{VersionedMessage, v0::Message},
    system_instruction,
};
use spl_associated_token_account::get_associated_token_address;
use std::{
    sync::{Arc, RwLock},
    vec,
};
use txn_maker::{
    pumpfun2,
    raydium_common::{self},
    raydium_library,
};

#[derive(Clone)]
pub struct RuntimeConfig {
    pub server_url: Arc<std::sync::Mutex<Option<String>>>,
    pub rpc_client: Arc<std::sync::Mutex<Option<RpcClient>>>,
    pub nlt_program: Arc<std::sync::Mutex<Option<String>>>,
    pub blockhash_cache: Arc<RwLock<Option<(solana_sdk::hash::Hash, std::time::Instant)>>>,
    pub pfun_global_cache:
        Arc<RwLock<Option<(pumpfun2::accounts::GlobalAccount, std::time::Instant)>>>,
}

impl std::fmt::Debug for RuntimeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeConfig")
            .field("server_url", &self.server_url)
            .field(
                "rpc_client",
                if self.rpc_client.lock().unwrap().is_some() {
                    &"<Initialized>"
                } else {
                    &"<None>"
                },
            )
            .field("nlt_program", &self.nlt_program)
            .field("blockhash_cache", &self.blockhash_cache.read().unwrap())
            .field(
                "pfun_global_cache",
                if let Ok(cache) = self.pfun_global_cache.read() {
                    if cache.is_some() {
                        &"<Initialized>"
                    } else {
                        &"<None>"
                    }
                } else {
                    &"<Lock Error>"
                },
            )
            .finish()
    }
}

pub struct TxnMaker {
    cfg: RuntimeConfig,
    _svc_thread: std::thread::JoinHandle<()>,
    svc_up: Arc<std::sync::atomic::AtomicBool>,
}

pub static TXN_MAKER: once_cell::sync::Lazy<std::sync::RwLock<TxnMaker>> =
    once_cell::sync::Lazy::new(|| {
        let server_url = Arc::new(std::sync::Mutex::new(None as Option<String>));
        let rpc_client = Arc::new(std::sync::Mutex::new(None as Option<RpcClient>));
        let svc_up = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let nlt_program = Arc::new(std::sync::Mutex::new(None as Option<String>));
        let blockhash_cache = Arc::new(RwLock::new(
            None::<(solana_sdk::hash::Hash, std::time::Instant)>,
        ));
        let pfun_global_cache = Arc::new(RwLock::new(
            None::<(pumpfun2::accounts::GlobalAccount, std::time::Instant)>,
        ));

        let runtime_cfg = RuntimeConfig {
            server_url: server_url.clone(),
            rpc_client: rpc_client.clone(),
            nlt_program: nlt_program.clone(),
            blockhash_cache: blockhash_cache.clone(),
            pfun_global_cache: pfun_global_cache.clone(),
        };

        let svc_thread = std::thread::spawn({
            {
                let svc_up = svc_up.clone();
                move || TxnMaker::svc_thread(runtime_cfg, svc_up.clone())
            }
        });

        let retv = RwLock::new(TxnMaker {
            cfg: RuntimeConfig {
                server_url: server_url.clone(),
                rpc_client,
                nlt_program: nlt_program.clone(),
                blockhash_cache: blockhash_cache.clone(),
                pfun_global_cache: pfun_global_cache.clone(),
            },
            _svc_thread: svc_thread,
            svc_up: svc_up.clone(),
        });

        retv
    });

#[derive(BorshDeserialize, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
struct RequestMeta {
    signer: String,

    payer: String,

    #[serde(rename = "durableNonce")]
    durable_nonce: Option<String>,

    #[serde(rename = "computeUnitPx")]
    compute_unit_px: Option<u64>,

    #[serde(rename = "computeUnitLimit")]
    compute_unit_limit: Option<u32>,

    #[serde(rename = "jitoTip")]
    jito_tip: Option<u64>,

    #[serde(rename = "blxrTip")]
    blxr_tip: Option<u64>,

    #[serde(rename = "nozomiTip")]
    nozomi_tip: Option<u64>,

    #[serde(rename = "zslotTip")]
    zslot_tip: Option<u64>,

    /// max slot
    #[serde(rename = "noLaterThan")]
    no_later_than: Option<u64>,

    #[serde(rename = "logStr")]
    log_str: Option<String>,

    #[serde(rename = "logData")]
    log_data: Option<Vec<u8>>,
}

#[derive(BorshDeserialize, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
struct MakeAMMv4Request {
    #[serde(flatten)]
    _meta: RequestMeta,

    #[serde(rename = "inAmount")]
    amount: u64,

    #[serde(rename = "baseOut")]
    base_out: bool,

    market: String,

    #[serde(rename = "inputToken")]
    input_token: String,

    slippage: u64,
}

#[derive(BorshDeserialize, PartialEq, Debug, serde::Deserialize, serde::Serialize)]
struct MakePFunRequest {
    #[serde(flatten)]
    _meta: RequestMeta,

    mint: String,

    #[serde(rename = "isBuy")]
    is_buy: bool,

    #[serde(rename = "inAmount")]
    amount: u64,

    #[serde(rename = "maxOrMin")]
    max_or_min: u64,

    #[serde(rename = "creatorWallet")]
    creator_wallet: Option<String>,
}

#[derive(
    BorshSerialize, BorshDeserialize, PartialEq, Debug, serde::Serialize, serde::Deserialize,
)]
struct MakeAMMv4Response {
    encoded64: Option<String>,
    error: Option<String>,
}

#[derive(
    BorshSerialize, BorshDeserialize, PartialEq, Debug, serde::Serialize, serde::Deserialize,
)]
struct MakePFunResponse {
    encoded64: Option<String>,
    error: Option<String>,
}

impl TxnMaker {
    #[tokio::main]
    pub(crate) async fn svc_thread(
        runtime_cfg: RuntimeConfig,
        up_barrier: Arc<std::sync::atomic::AtomicBool>,
    ) {
        while runtime_cfg
            .rpc_client
            .try_lock()
            .map_or(true, |rpc_client| rpc_client.is_none())
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
            eprintln!("Waiting for rpc_client to be set in svc_thread");
        }

        // Start blockhash updater thread
        std::thread::spawn({
            let rpc_client = runtime_cfg.rpc_client.clone();
            let blockhash_cache = runtime_cfg.blockhash_cache.clone();
            move || loop {
                if let Ok(rpc_client_guard) = rpc_client.lock() {
                    if let Some(client) = rpc_client_guard.as_ref() {
                        match client.get_latest_blockhash() {
                            Ok(blockhash) => match blockhash_cache.write() {
                                Ok(mut cache) => {
                                    *cache = Some((blockhash, std::time::Instant::now()));
                                }
                                Err(e) => {
                                    eprintln!(
                                        "Failed to acquire write lock for blockhash cache: {:?}",
                                        e
                                    );
                                }
                            },
                            Err(e) => {
                                eprintln!("Failed to update blockhash cache: {:?}", e);
                            }
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        });

        // Start global account updater thread
        std::thread::spawn({
            let rpc_client = runtime_cfg.rpc_client.clone();
            let pfun_global_cache = runtime_cfg.pfun_global_cache.clone();
            move || loop {
                if let Ok(rpc_client_guard) = rpc_client.lock() {
                    if let Some(client) = rpc_client_guard.as_ref() {
                        let pfun_global = pumpfun2::PumpFun::get_global_pda();
                        match client.get_account(&pfun_global) {
                            Ok(account) => {
                                match solana_sdk::borsh1::try_from_slice_unchecked::<
                                    pumpfun2::accounts::GlobalAccount,
                                >(&account.data)
                                {
                                    Ok(global_account) => match pfun_global_cache.write() {
                                        Ok(mut cache) => {
                                            *cache =
                                                Some((global_account, std::time::Instant::now()));
                                            eprintln!("Updated PumpFun global account cache");
                                        }
                                        Err(e) => {
                                            eprintln!(
                                                "Failed to acquire write lock for global account cache: {:?}",
                                                e
                                            );
                                        }
                                    },
                                    Err(e) => {
                                        eprintln!(
                                            "Failed to deserialize global account data: {:?}",
                                            e
                                        );
                                    }
                                }
                            }
                            Err(e) => {
                                eprintln!("Failed to update global account cache: {:?}", e);
                            }
                        }
                    }
                }
                // Check less frequently than blockhash since this changes rarely
                std::thread::sleep(std::time::Duration::from_secs(60)); // Update every minute
            }
        });

        while runtime_cfg
            .server_url
            .try_lock()
            .map_or(true, |server_url| server_url.is_none())
        {
            std::thread::sleep(std::time::Duration::from_millis(100));
            eprintln!("Waiting for server_url to be set");
        }

        let server_url = runtime_cfg.server_url.clone();

        eprintln!(
            "Starting TxnMaker svc_thread on {}",
            server_url.lock().unwrap().as_ref().unwrap()
        );

        static SSL_CREDS: once_cell::sync::Lazy<[Vec<u8>; 2]> = once_cell::sync::Lazy::new(|| {
            let ip_addrs: Vec<String> = local_ip_address::list_afinet_netifas()
                .map(|ad| Ok(ad.iter().map(|ad| ad.1.to_string()).collect()))
                .flatten()
                .unwrap();

            let rcgen::CertifiedKey { cert, key_pair } = rcgen::generate_simple_self_signed(
                vec![ip_addrs, vec!["localhost".to_string()]].concat(),
            )
            .unwrap();

            let cert = cert.pem().as_bytes().to_owned();
            let key = key_pair.serialize_pem().as_bytes().to_owned();

            [cert, key]
        });

        loop {
            {
                let router = axum::Router::new()
                    .route(
                        "/health_check",
                        axum::routing::get(TxnMaker::healthcheck_method),
                    )
                    .route(
                        "/pfun_swap",
                        axum::routing::post(TxnMaker::make_pfun_txn_method),
                    )
                    .route(
                        "/ammv4_swap",
                        axum::routing::post(TxnMaker::make_ammv4_txn_method),
                    )
                    .with_state(runtime_cfg.clone());

                let config = axum_server::tls_rustls::RustlsConfig::from_pem(
                    SSL_CREDS[0].clone(),
                    SSL_CREDS[1].clone(),
                )
                .await
                .unwrap();

                let server_url = server_url.lock().unwrap().clone().unwrap();

                let server_url = server_url
                    .strip_prefix("http://")
                    .or_else(|| server_url.strip_prefix("https://"))
                    .unwrap_or(&server_url);

                eprintln!(
                    "txn-maker-rustls-config: {:?}, server-url: {:?}",
                    config, server_url
                );

                let sock_addr = std::net::SocketAddr::parse_ascii(server_url.as_bytes());

                if sock_addr.is_err() {
                    eprintln!("txn-maker-sock_addr-parse-error: {:?}", sock_addr);
                    std::process::exit(1);
                }

                let sock_addr = sock_addr.unwrap();
                eprintln!("txn-maker-sock_addr: {:?}", sock_addr);

                let listener = tokio::net::TcpListener::bind(sock_addr).await.unwrap();

                up_barrier.store(true, std::sync::atomic::Ordering::Release);

                axum::serve(listener, router).await.unwrap_or_else(|e| {
                    eprintln!("txn-maker-srv-await: error: {:?}", e);
                });
            }

            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    pub fn start(&mut self, app_config: &AppConfig) {
        self.cfg
            .nlt_program
            .replace(app_config.nlt_program.clone())
            .expect("nlt_program");

        self.cfg
            .rpc_client
            .replace(Some(RpcClient::new(app_config.rpc_url.clone())))
            .expect("rpc_client");

        self.cfg
            .server_url
            .lock()
            .unwrap()
            .replace(app_config.bind_url.clone());

        eprintln!("txn-maker: starting with config: {:?}", self.cfg);

        let mut await_count = 0;

        loop {
            if self.up() {
                break;
            }

            std::thread::sleep(std::time::Duration::from_millis(100));

            await_count += 1;
            if await_count > 10 {
                eprintln!("TxnMaker svc_thread failed to start");
                std::process::exit(1);
            }
        }
    }

    pub fn up(&self) -> bool {
        self.cfg.server_url.lock().unwrap().is_some()
            && self.cfg.rpc_client.lock().unwrap().is_some()
            && self.svc_up.load(std::sync::atomic::Ordering::Relaxed)
    }

    async fn healthcheck_method(_: axum::extract::State<RuntimeConfig>) -> &'static str {
        "ok"
    }

    async fn make_pfun_txn(
        cfg: &RuntimeConfig,
        meta: &RequestMeta,
        mint: &str,
        is_buy: bool,
        amount: u64,
        max_or_min: u64,
        creator_wallet: Option<&str>,
    ) -> anyhow::Result<MakePFunResponse> {
        let rpc_client = cfg
            .rpc_client
            .lock()
            .map_err(|e| anyhow::anyhow!("Failed to acquire lock for RPC client: {}", e))?;

        //const PFUN_FEE_RECIPIENT: Pubkey =
        //    Pubkey::from_str_const("62qc2CNXwrYqQScmEdiZFFAnJR262PxWEuNQtxfafNgV");

        let payer_pk = Pubkey::from_str_const(&meta.payer);
        let signer_pk = Pubkey::from_str_const(&meta.signer);

        let token_mint = Pubkey::from_str_const(mint);

        let mint_ata = get_associated_token_address(&payer_pk, &token_mint);
        eprintln!("token_mint: {:?}; mint_ata: {:?}", token_mint, mint_ata);

        let create_ata_idp =
            spl_associated_token_account::instruction::create_associated_token_account_idempotent(
                &payer_pk,
                &payer_pk,
                &token_mint,
                &spl_token::ID,
            );

        //let cross_ata_idp =
        //    spl_associated_token_account::instruction::create_associated_token_account_idempotent(
        //        &payer_kp,
        //        &payer_kp,
        //        &Pubkey::from_str_const("So11111111111111111111111111111111111111112"), // SOL mint
        //        &spl_token::ID,
        //    );

        let pfun_global: Pubkey = pumpfun2::PumpFun::get_global_pda();

        let global_account = {
            let cache_read = cfg.pfun_global_cache.read().map_err(|e| {
                anyhow::anyhow!(
                    "Failed to acquire read lock for global account cache: {}",
                    e
                )
            })?;

            if let Some((cached_account, timestamp)) = &*cache_read {
                // Check if cache is too old (1 hour expiry)
                if timestamp.elapsed() < std::time::Duration::from_secs(3600) {
                    eprintln!("Using cached PumpFun global account");
                    cached_account.clone()
                } else {
                    // Fallback to RPC if cache is expired
                    drop(cache_read); // Release the read lock before making RPC call

                    eprintln!("PumpFun global account cache expired, fetching from RPC");
                    // Original RPC implementation
                    let account = rpc_client
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("RPC client not initialized"))?
                        .get_account(&pfun_global)
                        .map_err(|e| anyhow::anyhow!("Failed to get global account: {:?}", e))?;

                    solana_sdk::borsh1::try_from_slice_unchecked::<pumpfun2::accounts::GlobalAccount>(
                        &account.data,
                    )
                    .map_err(|e| anyhow::anyhow!("Failed to deserialize global account data: {:?}", e))?
                }
            } else {
                // Cache not initialized yet, use RPC
                drop(cache_read);

                eprintln!("PumpFun global account cache not initialized, fetching from RPC");
                // Original RPC implementation
                let account = rpc_client
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("RPC client not initialized"))?
                    .get_account(&pfun_global)
                    .map_err(|e| anyhow::anyhow!("Failed to get global account: {:?}", e))?;

                solana_sdk::borsh1::try_from_slice_unchecked::<pumpfun2::accounts::GlobalAccount>(
                    &account.data,
                )
                .map_err(|e| {
                    anyhow::anyhow!("Failed to deserialize global account data: {:?}", e)
                })?
            }
        };

        let pfun_insn = if is_buy {
            // Convert creator wallet string to Pubkey if provided
            let creator_pubkey = if let Some(creator_str) = creator_wallet {
                Some(Pubkey::from_str_const(creator_str))
            } else {
                None
            };

            pumpfun2::instructions::buy(
                rpc_client.as_ref().unwrap(),
                &payer_pk,
                &token_mint,
                //&&PFUN_FEE_RECIPIENT,
                &global_account.fee_recipient,
                pumpfun2::instructions::Buy {
                    amount,
                    max_sol_cost: max_or_min,
                },
                creator_pubkey.as_ref(), // Pass the creator reference if available
            )?
        } else {
            // Convert creator wallet string to Pubkey if provided
            let creator_pubkey = if let Some(creator_str) = creator_wallet {
                Some(Pubkey::from_str_const(creator_str))
            } else {
                None
            };

            pumpfun2::instructions::sell(
                rpc_client.as_ref().unwrap(),
                &payer_pk,
                &token_mint,
                //&&PFUN_FEE_RECIPIENT,
                &global_account.fee_recipient,
                pumpfun2::instructions::Sell {
                    amount: amount,
                    min_sol_output: max_or_min,
                },
                creator_pubkey.as_ref(), // Pass the creator reference if available
            )?
        };

        let compute_limit_insn = compute_budget::ComputeBudgetInstruction::set_compute_unit_limit(
            meta.compute_unit_limit.unwrap_or(120_000),
        );

        let compute_px_insn = compute_budget::ComputeBudgetInstruction::set_compute_unit_price(
            meta.compute_unit_px.unwrap_or(666_666),
        );

        let jito_ins = TxnMaker::get_jito_tip_ix(meta.jito_tip.unwrap_or(0), &payer_pk);

        let blxr_ins = TxnMaker::get_blxr_tip_ix(meta.blxr_tip.unwrap_or(0), &payer_pk);

        let noz_ins = TxnMaker::get_noz_tip_ix(meta.nozomi_tip.unwrap_or(0), &payer_pk);

        let zslot_ins = TxnMaker::get_zslot_tip_ix(meta.zslot_tip.unwrap_or(0), &payer_pk);

        let nlt_ins = TxnMaker::get_no_later_than_ix(&cfg, meta.no_later_than)
            .context("get_no_later_than_ix")?;

        // Durable nonce
        let duranonce_ins = meta.durable_nonce.as_ref().map_or(Vec::new(), |x| {
            let nonce_pubkey = Pubkey::from_str_const(x);
            let ix =
                solana_sdk::system_instruction::advance_nonce_account(&nonce_pubkey, &signer_pk);
            vec![ix]
        });

        // Log ixs
        let log_ixs = TxnMaker::get_log_ixs(meta.log_str.clone(), meta.log_data.clone());

        let blockhash = if let Some(nonce_str) = meta.durable_nonce.as_ref() {
            let nonce_pubkey = Pubkey::from_str_const(nonce_str);
            let client = rpc_client
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("RPC client not initialized"))?;
            let nonce_account = client.get_account(&nonce_pubkey)?;
            let nonce_data = solana_rpc_client_nonce_utils::data_from_account(&nonce_account)?;
            nonce_data.blockhash()
        } else {
            // Use cached blockhash
            let cache_read = cfg.blockhash_cache.read().map_err(|e| {
                anyhow::anyhow!("Failed to acquire read lock for blockhash cache: {}", e)
            })?;
            let (bh, _) = cache_read.ok_or_else(|| {
                anyhow::anyhow!(
                    "Blockhash cache not initialized, TxnMaker service might be starting"
                )
            })?;
            bh
        };

        let msg = VersionedMessage::V0(
            Message::try_compile(
                &payer_pk,
                &[
                    duranonce_ins,
                    vec![compute_limit_insn, compute_px_insn],
                    nlt_ins,
                    if is_buy { vec![create_ata_idp] } else { vec![] },
                    vec![pfun_insn],
                    jito_ins,
                    blxr_ins,
                    noz_ins,
                    zslot_ins,
                    log_ixs,
                ]
                .concat(),
                &[],
                blockhash,
            )
            .unwrap(),
        );

        let encoded_msg = general_purpose::STANDARD.encode(msg.serialize());

        Ok(MakePFunResponse {
            encoded64: Some(encoded_msg),
            error: None,
        })
    }

    async fn make_pfun_txn_method(
        axum::extract::State(cfg): axum::extract::State<RuntimeConfig>,
        req: axum::Json<MakePFunRequest>,
    ) -> (axum::http::StatusCode, axum::Json<MakePFunResponse>) {
        let pfun_res = TxnMaker::make_pfun_txn(
            &cfg,
            &req.0._meta,
            &req.0.mint,
            req.0.is_buy,
            req.0.amount,
            req.0.max_or_min,
            req.0.creator_wallet.as_deref(),
        )
        .await;

        match pfun_res {
            Err(err) => {
                eprintln!("make_pfun_txn: err: {:?}", err);
                (
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(MakePFunResponse {
                        encoded64: None,
                        error: Some(err.to_string()),
                    }),
                )
            }
            Ok(response) => (axum::http::StatusCode::OK, axum::Json(response)),
        }
    }

    async fn make_ammv4_txn(
        cfg: &RuntimeConfig,
        meta: &RequestMeta,
        market: &str,
        input_token: &str,
        amount: u64,
        base_out: bool,
        slippage: u64,
    ) -> anyhow::Result<MakeAMMv4Response> {
        let rpc_client = cfg.rpc_client.lock().unwrap();

        let pool_id = Pubkey::from_str_const(&market);
        let user_input_token_mint = Pubkey::from_str_const(&input_token);
        let payer_pubkey = Pubkey::from_str_const(&meta.payer);

        let input_token_ata = get_associated_token_address(&payer_pubkey, &user_input_token_mint);
        eprintln!("user_token_ata: {:?}", input_token_ata);

        let swap_cmd = raydium_library::AmmCommands::Swap {
            pool_id,
            user_input_token: input_token_ata,
            user_input_token_mint,
            user_output_token: None,
            amount_specified: amount,
            base_out: base_out,
        };

        let mut ray_cfg = raydium_common::common_types::CommonConfig::default();

        ray_cfg.set_amm_program("675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8");
        ray_cfg.set_openbook_program("srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX");
        ray_cfg.set_slippage(slippage);

        eprintln!("swap_cmd: {:?}", swap_cmd);

        let ray_insns = raydium_library::process_amm_commands(
            swap_cmd,
            &payer_pubkey,
            &rpc_client.as_ref().unwrap(),
            &ray_cfg,
        )?;

        let ray_insns = ray_insns.ok_or(anyhow::anyhow!("no ray instructions"))?;

        let mut compute_insns = Vec::new();

        compute_insns.push(
            compute_budget::ComputeBudgetInstruction::set_compute_unit_limit(
                meta.compute_unit_limit.unwrap_or(100_000),
            ),
        );

        compute_insns.push(
            compute_budget::ComputeBudgetInstruction::set_compute_unit_price(
                meta.compute_unit_px.unwrap_or(666_666),
            ),
        );

        // tip instructions
        let jito_ins = TxnMaker::get_jito_tip_ix(meta.jito_tip.unwrap_or(0), &payer_pubkey);
        let blxr_ins = TxnMaker::get_blxr_tip_ix(meta.blxr_tip.unwrap_or(0), &payer_pubkey);
        let noz_ins = TxnMaker::get_noz_tip_ix(meta.nozomi_tip.unwrap_or(0), &payer_pubkey);
        let zslot_ins = TxnMaker::get_zslot_tip_ix(meta.zslot_tip.unwrap_or(0), &payer_pubkey);

        // NLT ix
        let nlt_ins = TxnMaker::get_no_later_than_ix(&cfg, meta.no_later_than).unwrap();

        let signer_pk = Pubkey::from_str_const(&meta.signer);
        let payer_kp = Pubkey::from_str_const(&meta.payer);

        // Durable nonce
        let duranonce_ins = meta.durable_nonce.as_ref().map_or(Vec::new(), |x| {
            let nonce = Pubkey::from_str_const(x);
            let ix = solana_sdk::system_instruction::advance_nonce_account(&nonce, &signer_pk);
            vec![ix]
        });

        // Log ixs
        let log_ixs = TxnMaker::get_log_ixs(meta.log_str.clone(), meta.log_data.clone());

        let encoded_txn = {
            let blockhash = if let Some(nonce_str) = meta.durable_nonce.as_ref() {
                let nonce_pubkey = Pubkey::from_str_const(nonce_str);
                let client = rpc_client
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("RPC client not initialized"))?;
                let nonce_account = client.get_account(&nonce_pubkey)?;
                let nonce_data = solana_rpc_client_nonce_utils::data_from_account(&nonce_account)?;
                nonce_data.blockhash()
            } else {
                // Use cached blockhash
                let cache_read = cfg.blockhash_cache.read().unwrap();
                let (bh, _) = cache_read.ok_or_else(|| {
                    anyhow::anyhow!(
                        "Blockhash cache not initialized, TxnMaker service might be starting"
                    )
                })?;
                bh
            };

            let msg = VersionedMessage::V0(
                Message::try_compile(
                    //&payer_pubkey,
                    &payer_kp,
                    &([
                        duranonce_ins,
                        compute_insns,
                        nlt_ins,
                        ray_insns,
                        jito_ins,
                        blxr_ins,
                        noz_ins,
                        zslot_ins,
                        log_ixs,
                    ]
                    .concat()),
                    &[],
                    blockhash,
                )
                .unwrap(),
            );

            let static_account_keys = msg.static_account_keys();
            let expected_signer_keys =
                &static_account_keys[0..msg.header().num_required_signatures as usize];

            eprintln!(
                "static_account-expected_signer_keys: {:?}",
                expected_signer_keys
            );

            general_purpose::STANDARD.encode(msg.serialize())
        };

        Ok(MakeAMMv4Response {
            encoded64: Some(encoded_txn),
            error: None,
        })
    }

    async fn make_ammv4_txn_method(
        axum::extract::State(cfg): axum::extract::State<RuntimeConfig>,
        req: axum::Json<MakeAMMv4Request>,
    ) -> (axum::http::StatusCode, axum::Json<MakeAMMv4Response>) {
        let ammv4_res = TxnMaker::make_ammv4_txn(
            &cfg,
            &req.0._meta,
            &req.0.market,
            &req.0.input_token,
            req.0.amount,
            req.0.base_out,
            req.0.slippage,
        )
        .await;

        if ammv4_res.is_err() {
            let err = ammv4_res.err().unwrap();
            eprintln!("make_ammv4_txn: err: {:?}", err);
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(MakeAMMv4Response {
                    encoded64: None,
                    error: Some(err.to_string()),
                }),
            )
        } else {
            (axum::http::StatusCode::OK, axum::Json(ammv4_res.unwrap()))
        }
    }

    pub fn get_blxr_tip_ix(
        amount: u64,
        payer: &Pubkey,
    ) -> Vec<solana_sdk::instruction::Instruction> {
        if amount == 0 {
            Vec::new()
        } else {
            static BLXR_WALLETS: once_cell::sync::Lazy<Vec<Pubkey>> =
                once_cell::sync::Lazy::new(|| {
                    vec![
                        Pubkey::from_str_const("HWEoBxYs7ssKuudEjzjmpfJVX7Dvi7wescFsVx2L5yoY"),
                        Pubkey::from_str_const("95cfoy472fcQHaw4tPGBTKpn6ZQnfEPfBgDQx6gcRmRg"),
                        Pubkey::from_str_const("3UQUKjhMKaY2S6bjcQD6yHB7utcZt5bfarRCmctpRtUd"),
                        Pubkey::from_str_const("FogxVNs6Mm2w9rnGL1vkARSwJxvLE8mujTv3LK8RnUhF"),
                    ]
                });

            let blxr_wallets = BLXR_WALLETS.as_ref() as &Vec<Pubkey>;

            let blxr_wallet = blxr_wallets.choose(&mut rand::rng()).unwrap();

            let ix = system_instruction::transfer(payer, blxr_wallet, amount);
            vec![ix]
        }
    }

    pub fn get_zslot_tip_ix(
        amount: u64,
        payer: &Pubkey,
    ) -> Vec<solana_sdk::instruction::Instruction> {
        if amount == 0 {
            return Vec::new();
        }

        static ZSLOT_WALLETS: once_cell::sync::Lazy<Vec<Pubkey>> =
            once_cell::sync::Lazy::new(|| {
                vec![
                    Pubkey::from_str_const("6fQaVhYZA4w3MBSXjJ81Vf6W1EDYeUPXpgVQ6UQyU1Av"),
                    Pubkey::from_str_const("4HiwLEP2Bzqj3hM2ENxJuzhcPCdsafwiet3oGkMkuQY4"),
                    Pubkey::from_str_const("7toBU3inhmrARGngC7z6SjyP85HgGMmCTEwGNRAcYnEK"),
                    Pubkey::from_str_const("8mR3wB1nh4D6J9RUCugxUpc6ya8w38LPxZ3ZjcBhgzws"),
                    Pubkey::from_str_const("6SiVU5WEwqfFapRuYCndomztEwDjvS5xgtEof3PLEGm9"),
                    Pubkey::from_str_const("TpdxgNJBWZRL8UXF5mrEsyWxDWx9HQexA9P1eTWQ42p"),
                    Pubkey::from_str_const("D8f3WkQu6dCF33cZxuAsrKHrGsqGP2yvAHf8mX6RXnwf"),
                    Pubkey::from_str_const("GQPFicsy3P3NXxB5piJohoxACqTvWE9fKpLgdsMduoHE"),
                    Pubkey::from_str_const("Ey2JEr8hDkgN8qKJGrLf2yFjRhW7rab99HVxwi5rcvJE"),
                    Pubkey::from_str_const("4iUgjMT8q2hNZnLuhpqZ1QtiV8deFPy2ajvvjEpKKgsS"),
                    Pubkey::from_str_const("3Rz8uD83QsU8wKvZbgWAPvCNDU6Fy8TSZTMcPm3RB6zt"),
                ]
            });

        let zslot_wallets = ZSLOT_WALLETS.as_ref() as &Vec<Pubkey>;

        let zslot_wallet = zslot_wallets.choose(&mut rand::rng()).unwrap();

        let ix = system_instruction::transfer(payer, zslot_wallet, amount);

        vec![ix]
    }

    pub fn get_noz_tip_ix(
        amount: u64,
        payer: &Pubkey,
    ) -> Vec<solana_sdk::instruction::Instruction> {
        if amount == 0 {
            return Vec::new();
        }

        static NOZ_WALLETS: once_cell::sync::Lazy<Vec<Pubkey>> = once_cell::sync::Lazy::new(|| {
            vec![
                Pubkey::from_str_const("TEMPaMeCRFAS9EKF53Jd6KpHxgL47uWLcpFArU1Fanq"),
                Pubkey::from_str_const("noz3jAjPiHuBPqiSPkkugaJDkJscPuRhYnSpbi8UvC4"),
                Pubkey::from_str_const("noz3str9KXfpKknefHji8L1mPgimezaiUyCHYMDv1GE"),
                Pubkey::from_str_const("noz6uoYCDijhu1V7cutCpwxNiSovEwLdRHPwmgCGDNo"),
                Pubkey::from_str_const("noz9EPNcT7WH6Sou3sr3GGjHQYVkN3DNirpbvDkv9YJ"),
                Pubkey::from_str_const("nozc5yT15LazbLTFVZzoNZCwjh3yUtW86LoUyqsBu4L"),
                Pubkey::from_str_const("nozFrhfnNGoyqwVuwPAW4aaGqempx4PU6g6D9CJMv7Z"),
                Pubkey::from_str_const("nozievPk7HyK1Rqy1MPJwVQ7qQg2QoJGyP71oeDwbsu"),
                Pubkey::from_str_const("noznbgwYnBLDHu8wcQVCEw6kDrXkPdKkydGJGNXGvL7"),
                Pubkey::from_str_const("nozNVWs5N8mgzuD3qigrCG2UoKxZttxzZ85pvAQVrbP"),
                Pubkey::from_str_const("nozpEGbwx4BcGp6pvEdAh1JoC2CQGZdU6HbNP1v2p6P"),
                Pubkey::from_str_const("nozrhjhkCr3zXT3BiT4WCodYCUFeQvcdUkM7MqhKqge"),
                Pubkey::from_str_const("nozrwQtWhEdrA6W8dkbt9gnUaMs52PdAv5byipnadq3"),
                Pubkey::from_str_const("nozUacTVWub3cL4mJmGCYjKZTnE9RbdY5AP46iQgbPJ"),
                Pubkey::from_str_const("nozWCyTPppJjRuw2fpzDhhWbW355fzosWSzrrMYB1Qk"),
                Pubkey::from_str_const("nozWNju6dY353eMkMqURqwQEoM3SFgEKC6psLCSfUne"),
                Pubkey::from_str_const("nozxNBgWohjR75vdspfxR5H9ceC7XXH99xpxhVGt3Bb"),
            ]
        });

        let noz_wallets = NOZ_WALLETS.as_ref() as &Vec<Pubkey>;

        let noz_wallet = noz_wallets.choose(&mut rand::rng()).unwrap();

        let ix = system_instruction::transfer(payer, noz_wallet, amount);

        vec![ix]
    }

    pub fn get_jito_tip_ix(
        amount: u64,
        payer: &Pubkey,
    ) -> Vec<solana_sdk::instruction::Instruction> {
        if amount == 0 {
            return Vec::new();
        }

        /// https://jito-foundation.gitbook.io/mev/mev-payment-and-distribution/on-chain-addresses#mainnet
        static JITO_WALLETS: once_cell::sync::Lazy<Vec<Pubkey>> =
            once_cell::sync::Lazy::new(|| {
                vec![
                    Pubkey::from_str_const("96gYZGLnJYVFmbjzopPSU6QiEV5fGqZNyN9nmNhvrZU5"),
                    Pubkey::from_str_const("HFqU5x63VTqvQss8hp11i4wVV8bD44PvwucfZ2bU7gRe"),
                    Pubkey::from_str_const("Cw8CFyM9FkoMi7K7Crf6HNQqf4uEMzpKw6QNghXLvLkY"),
                    Pubkey::from_str_const("ADaUMid9yfUytqMBgopwjb2DTLSokTSzL1zt6iGPaS49"),
                    Pubkey::from_str_const("DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh"),
                    Pubkey::from_str_const("ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt"),
                    Pubkey::from_str_const("DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL"),
                    Pubkey::from_str_const("3AVi9Tg9Uo68tJfuvoKvqKNWKkC5wPdSSdeBnizKZ6jT"),
                ]
            });

        let jito_wallets = JITO_WALLETS.as_ref() as &Vec<Pubkey>;

        let jito_wallet = jito_wallets.choose(&mut rand::rng()).unwrap();

        let ix = system_instruction::transfer(payer, jito_wallet, amount);

        vec![ix]
    }

    pub fn get_no_later_than_ix(
        cfg: &RuntimeConfig,
        nlt_slot: Option<u64>,
    ) -> anyhow::Result<Vec<solana_sdk::instruction::Instruction>> {
        if nlt_slot.is_none() || nlt_slot.is_some_and(|x| x == 0) {
            return Ok(Vec::new());
        }

        if cfg.nlt_program.lock().unwrap().is_none() {
            return Err(anyhow::anyhow!("no nlt program"));
        }

        let nlt_slot = nlt_slot.unwrap();

        let program_id = Pubkey::from_str_const(cfg.nlt_program.lock().unwrap().as_ref().unwrap());
        let data = u64::to_le_bytes(nlt_slot);
        let accounts = vec![];

        let ix =
            solana_program::instruction::Instruction::new_with_bytes(program_id, &data, accounts);

        Ok(vec![ix])
    }

    pub fn get_log_ixs(
        log_str: Option<String>,
        log_data: Option<Vec<u8>>,
    ) -> Vec<solana_sdk::instruction::Instruction> {
        let mut log_ixs = Vec::new();

        if let Some(log_str) = log_str {
            let ix = spl_memo::build_memo(log_str.as_bytes(), &vec![]);
            log_ixs.push(ix);
        }

        if let Some(log_data) = log_data {
            let equiv_str = log_data
                .iter()
                .map(|x| format!("{:02x}", x))
                .collect::<String>();

            let ix = spl_memo::build_memo(equiv_str.as_bytes(), &vec![]);
            log_ixs.push(ix);
        }

        log_ixs
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AppConfig {
    pub rpc_url: String,
    pub bind_url: String,
    pub nlt_program: Option<String>,
}

#[derive(clap::Parser)]
struct Args {
    //#[clap(short, long, default_value = "http://127.0.0.1:33669")]
    //bind_url: String,
    //#[clap(short, long, default_value = "http://127.0.0.1:8899")]
    //rpc_url: String,
    //#[clap(long)]
    //nlt_program: Option<String>,
    #[clap(short, long)]
    config_file: std::path::PathBuf,
}

fn main() {
    let args = Args::parse();

    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("txn-maker: failed to install rustls crypto provider");

    let config_file = std::fs::File::open(args.config_file).unwrap();

    let config: AppConfig = serde_yaml::from_reader(config_file).unwrap();

    eprintln!("txn-maker: config: {:?}", config);

    TXN_MAKER.write().unwrap().start(&config);

    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use solana_sdk::signer::Signer;

    use super::*;

    static INIT: std::sync::Once = std::sync::Once::new();

    static HTTP_CLIENT: once_cell::sync::Lazy<reqwest::Client> =
        once_cell::sync::Lazy::new(|| reqwest::Client::builder().build().unwrap());

    fn init() {
        INIT.call_once(|| {
            rustls::crypto::ring::default_provider()
                .install_default()
                .expect("txn-maker: failed to install rustls crypto provider");
        });
    }

    #[tokio::test]
    async fn test_txn_maker_bringup() {
        init();

        let server_url = Arc::new(std::sync::Mutex::new(None as Option<String>));
        let rpc_client = Arc::new(std::sync::Mutex::new(None as Option<RpcClient>));
        let svc_up = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let nlt_program = Arc::new(std::sync::Mutex::new(None as Option<String>));
        let blockhash_cache = Arc::new(RwLock::new(
            None::<(solana_sdk::hash::Hash, std::time::Instant)>,
        ));
        let pfun_global_cache = Arc::new(RwLock::new(
            None::<(pumpfun2::accounts::GlobalAccount, std::time::Instant)>,
        ));

        let runtime_cfg = RuntimeConfig {
            server_url: server_url.clone(),
            rpc_client: rpc_client.clone(),
            nlt_program: nlt_program.clone(),
            blockhash_cache: blockhash_cache.clone(),
            pfun_global_cache: pfun_global_cache.clone(),
        };

        let svc_thread = std::thread::spawn({
            {
                let svc_up = svc_up.clone();
                move || TxnMaker::svc_thread(runtime_cfg, svc_up.clone())
            }
        });

        let mut txn_maker = TxnMaker {
            cfg: RuntimeConfig {
                server_url,
                rpc_client,
                nlt_program,
                blockhash_cache,
                pfun_global_cache: Arc::new(RwLock::new(
                    None::<(pumpfun2::accounts::GlobalAccount, std::time::Instant)>,
                )),
            },
            _svc_thread: svc_thread,
            svc_up,
        };

        assert!(!txn_maker.up());

        let args = AppConfig {
            bind_url: std::env::var("BIND_URL").unwrap_or("http://127.0.0.1:33669".to_string()),
            rpc_url: std::env::var("RPC_URL").unwrap_or("http://127.0.0.1:8899".to_string()),
            nlt_program: std::env::var("NLT_PROGRAM").ok(),
        };

        txn_maker.start(&args);

        assert!(txn_maker.up());

        let req = HTTP_CLIENT
            .get(format!("{}/health_check", args.bind_url).as_str())
            .build()
            .unwrap();

        let resp = HTTP_CLIENT.execute(req).await.unwrap();

        assert_eq!(resp.status(), 200);

        assert_eq!(resp.text().await.unwrap(), "ok");
    }

    #[tokio::test]
    async fn test_txn_maker_make_pfun_txn() {
        init(); // Ensure rustls provider is installed

        let args = AppConfig {
            bind_url: std::env::var("BIND_URL").unwrap_or("http://127.0.0.1:33679".to_string()),
            // Use a non-standard port for testing to avoid conflicts
            rpc_url: std::env::var("RPC_URL").unwrap_or("http://127.0.0.1:8899".to_string()),
            nlt_program: std::env::var("NLT_PROGRAM").ok(),
        };

        // Start the global TXN_MAKER service
        TXN_MAKER.write().unwrap().start(&args);

        // Wait for the service to come up
        let mut await_count = 0;
        while !TXN_MAKER.read().unwrap().up() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            await_count += 1;
            if await_count > 25 {
                // ~5 seconds timeout
                panic!("TxnMaker service failed to start in time for test");
            }
        }

        // Manually initialize the blockhash cache for the test since the background
        // updater might fail if no local RPC is running.
        {
            let txn_maker = TXN_MAKER.read().unwrap();
            let mut cache = txn_maker.cfg.blockhash_cache.write().unwrap();
            *cache = Some((
                solana_sdk::hash::Hash::new_unique(),
                std::time::Instant::now(),
            ));
        }

        let test_signer = solana_sdk::signature::Keypair::new();

        eprintln!(
            "txn-maker-test: using test-signer: {:?}, pubkey: {}",
            test_signer.to_base58_string(),
            test_signer.pubkey().to_string()
        );

        let test_mint = Pubkey::from_str_const("Ab2eDfKEbmaNo9ApsMvJY387cknoAtkZkQpDte5Npump"); // USDC

        let pf_req = MakePFunRequest {
            _meta: RequestMeta {
                signer: test_signer.pubkey().to_string(),
                payer: test_signer.pubkey().to_string(),
                durable_nonce: None,
                compute_unit_px: Some(666_666),
                compute_unit_limit: Some(150_000),
                jito_tip: Some(0),
                blxr_tip: Some(0),
                nozomi_tip: Some(0),
                zslot_tip: Some(0),
                no_later_than: None,
                log_str: None,
                log_data: None,
            },
            mint: test_mint.to_string(),
            amount: 1_000_000_000,
            is_buy: true,
            max_or_min: 900_000_000,
            creator_wallet: Some("dickcabvcrm6PZvqxDLAW22y2L85yaowK6Hka8PJoux".into()),
        };

        eprintln!(
            "txn-maker-test: make-pfun-txn: {}",
            serde_json::to_string(&pf_req).unwrap()
        );

        let req = HTTP_CLIENT
            .post(format!("{}/pfun_swap", args.bind_url).as_str())
            .json(&pf_req)
            .build()
            .unwrap();

        eprintln!("txn-maker-test: make-pfun-txn: {:?}", req);

        let resp = HTTP_CLIENT.execute(req).await.unwrap();

        assert_eq!(resp.status(), 200);

        let resp = resp.json::<MakePFunResponse>().await.unwrap();

        assert!(resp.encoded64.is_some());
        assert!(resp.error.is_none());

        let encoded64 = resp.encoded64.unwrap();
        let decoded = general_purpose::STANDARD.decode(encoded64);
        assert!(decoded.is_ok());

        let decoded = decoded.unwrap();

        eprintln!("txn-maker-test: make-pfun-txn: {:?}", decoded);

        assert!(!decoded.is_empty());
    }
}
