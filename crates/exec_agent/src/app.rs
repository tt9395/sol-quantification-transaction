use std::{collections::HashSet, env, sync::Arc};

use anyhow::{Context, Result, anyhow};
use prometheus::{Encoder, Registry};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::{
    commitment_config::{CommitmentConfig, CommitmentLevel},
    pubkey::Pubkey,
    signature::Signer,
    signer::keypair::Keypair,
};
use tokio::task::JoinHandle;
use tracing::{error, info};
use trade_server::{
    TradeServer,
    event_coordinator::GenericEventCoordinator,
    event_source::RedisEventSource,
    execution,
    execution::{JitoMetrics, OrderExecutor, SolanaOrderExecutorBuilder, order::SimulationMode},
    notifier::{
        self, ConsoleNotifier, NotificationConfig, NotificationRegistry, Notifier, TelegramNotifier,
    },
    position::{InMemoryPositionManager, PositionManager},
    position_closer::{PositionCloser, SimplePositionCloser, SolanaRpcDataProvider},
    signal::SignalGenerator,
};
use warp::Filter;

use crate::{
    blacklist_service::{BlacklistService, InMemoryBlacklistService, RedisBlacklistService},
    config::SniperTradeServerConfig,
    sig_gen::SniperSignalGenerator,
    wallet_service::WalletService,
};

pub async fn run() -> Result<()> {
    // Parse command line arguments to get config file path
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        error!("Usage: {} <config_file_path>", args[0]);
        std::process::exit(1);
    }

    let config_path = &args[1];
    info!(config_path, "Loading configuration");

    // Load configuration
    let config = SniperTradeServerConfig::from_file(config_path)
        .with_context(|| format!("read config file: {}", config_path))?;

    // register all known submitters
    execution::register_all_submitters();

    // Create components
    let redis_event_source =
        RedisEventSource::new(&config.redis.redis_url, config.redis.queue_key.clone())
            .await
            .with_context(|| {
                format!(
                    "create redis event source with url: {}",
                    config.redis.redis_url
                )
            })?;

    // Create Prometheus registry for metrics
    let registry = Registry::new();

    // Load keypair for order execution
    let keypair = get_keypair().context("load keypair for order execution")?;
    let wallet_pubkey = keypair.pubkey();

    // --- Wallet Service Initialization ---
    let wallet_service = create_and_start_wallet_service(&config, &registry)
        .context("create and start wallet service")?;

    // --- Blacklist Service Initialization ---
    let blacklist_service = create_blacklist_service(&config)
        .await
        .context("create blacklist service")?;
    info!("Initialized Wallet Blacklist Service");

    // Keep track of the handle if needed for graceful shutdown (currently unused)
    let _wallet_service_handle = wallet_service.clone().start_background_updater(); // Clone Arc to start updater

    let event_coordinator = Arc::new(GenericEventCoordinator::new(
        Box::new(redis_event_source),
        chrono::TimeDelta::milliseconds(200),
    ));
    let notifier = create_notifier(&config).context("create notifier")?;
    let position_manager = create_position_manager(&config, &registry.clone());
    let order_executor = create_order_executor(&config, &registry.clone(), &keypair)
        .await
        .context("create order executor")?;

    let signal_generators = create_signal_generators(
        &config,
        &registry,
        Arc::clone(&wallet_service),
        Arc::clone(&blacklist_service),
    )
    .context("Create signal generators")?;

    // Get max_sell_failures from config or use a default
    let max_sell_failures = config.position.max_sell_failures.unwrap_or(3);
    info!(max_sell_failures, "Using max sell failures configuration");

    // Create and run trade server
    let mut trade_server = TradeServer::new(
        event_coordinator,
        signal_generators,
        notifier,
        Arc::clone(&position_manager), // Clone Arc for trade server
        order_executor,
        config.position.take_profit_threshold,
        config.position.stop_loss_threshold,
        max_sell_failures,
        registry.clone(),
    );

    start_metrics_server(registry.clone(), config.metrics_port); // Clone registry for metrics server

    // --- Position Closer Initialization (if enabled) ---
    if let Some(closer_config) = &config.position_closer {
        if closer_config.enabled {
            info!("Position Closer is enabled. Initializing...");

            // Use the same RPC URL as the executor
            let rpc_url = config
                .execution
                .rpc_url
                .clone()
                .or_else(|| env::var("RPC_URL").ok())
                .ok_or(anyhow::anyhow!(
                    "RPC_URL environment variable required for Position Closer"
                ))?;

            let commitment_str = closer_config
                .rpc_commitment_level
                .as_deref()
                .unwrap_or("confirmed");
            let rpc_commitment_level = commitment_str.parse::<CommitmentLevel>().map_err(|_| {
                anyhow!(
                    "Invalid position_closer rpc_commitment_level: {}",
                    commitment_str
                )
            })?;

            let closer_rpc_client = Arc::new(RpcClient::new_with_commitment(
                rpc_url.clone(),
                CommitmentConfig {
                    commitment: rpc_commitment_level,
                },
            ));
            let rpc_data_provider = Arc::new(SolanaRpcDataProvider::new(closer_rpc_client));

            let position_closer = SimplePositionCloser::builder()
                .position_manager(Arc::clone(&position_manager))
                .rpc_data_provider(rpc_data_provider)
                .wallet_pubkey(wallet_pubkey) // Use the pubkey from the loaded keypair
                .check_interval(tokio::time::Duration::from_secs(
                    closer_config.check_interval_seconds,
                ))
                .position_age_threshold_slots(closer_config.position_age_threshold_slots)
                .rpc_commitment_level(rpc_commitment_level)
                .only_pumpfun_tokens(closer_config.only_pumpfun_tokens.unwrap_or(false))
                .build()
                .context("Failed to build SimplePositionCloser")?;

            info!("Starting Position Closer background task...");
            tokio::spawn(async move {
                if let Err(e) = position_closer.run().await {
                    error!(error = ?e, "Position Closer task failed");
                }
            });
        }
    }

    info!("Starting sniper trade server");
    trade_server.run().await?;
    info!("Sniper trade server completed");

    Ok(())
}

fn create_and_start_wallet_service(
    config: &SniperTradeServerConfig,
    registry: &Registry,
) -> Result<Arc<WalletService>> {
    info!("Initializing Wallet Service...");
    // Get static wallets from config
    let config_wallets: HashSet<String> = config
        .sniper
        .watched_wallets
        .clone()
        .unwrap_or_default()
        .into_iter()
        .collect();

    // Create the WalletService instance
    let wallet_service = WalletService::new(
        config.wallet_service.clone(), // Pass the specific WalletServiceConfig
        config_wallets,
        registry, // Pass registry for metrics initialization
    )
    .context("Failed to create WalletService")?;

    // Start the background updater task and return the service Arc
    Ok(Arc::new(wallet_service))
}

fn create_notifier(config: &SniperTradeServerConfig) -> Result<Arc<dyn Notifier>> {
    let notifier = match config.notifier.type_name.as_str() {
        "console" => {
            info!("Using console notifier");
            let mut registry = NotificationRegistry::new();
            registry.register_config(
                "sniper",
                NotificationConfig {
                    enabled: true,
                    telegram_chat_ids: vec![],
                },
            );
            let notifier: Arc<dyn Notifier> = Arc::new(ConsoleNotifier::new(registry));
            notifier
        }
        "telegram" => {
            info!("Using Telegram notifier");
            let bot_token = config.notifier.telegram_bot_token.clone()
                .or_else(|| env::var("TELEGRAM_TOKEN").ok())
                .ok_or_else(|| {
                    anyhow::anyhow!("Telegram bot token required from config or TELEGRAM_TOKEN environment variable")
                })?;

            let chat_ids = config.notifier.telegram_chat_ids.clone().ok_or_else(|| {
                anyhow::anyhow!("Telegram chat IDs required when using telegram notifier")
            })?;

            // Default to true if the config flag is missing
            let signal_enabled = config.notifier.enable_signal_notifications.unwrap_or(true);
            let position_enabled = config
                .notifier
                .enable_position_notifications
                .unwrap_or(true);

            let mut registry = NotificationRegistry::new();
            registry.register_config(
                notifier::SIGNAL_NOTIFICATION,
                NotificationConfig {
                    enabled: signal_enabled,
                    telegram_chat_ids: chat_ids.clone(),
                },
            );
            registry.register_config(
                notifier::POSITION_NOTIFICATION,
                NotificationConfig {
                    enabled: position_enabled,
                    telegram_chat_ids: chat_ids,
                },
            );
            let notifier: Arc<dyn Notifier> = Arc::new(TelegramNotifier::new(registry, &bot_token));
            notifier
        }
        _ => {
            return Err(anyhow::anyhow!(
                "Unknown notifier type: {}",
                config.notifier.type_name
            ));
        }
    };
    Ok(notifier)
}

fn create_position_manager(
    config: &SniperTradeServerConfig,
    registry: &Registry,
) -> Arc<dyn PositionManager> {
    info!("Creating in-memory position manager");
    let position_manager = InMemoryPositionManager::new(
        config.position.trade_amount_sol,
        config.position.initial_sol_balance,
        chrono::Duration::seconds(config.position.max_holding_period_seconds as i64),
        config.position.max_open_positions,
        registry,
    );

    Arc::new(position_manager)
}

/// Helper function to load keypair
fn get_keypair() -> Result<Keypair> {
    if let Ok(keypair_string) = env::var("SOLANA_PRIVATE_KEY") {
        // Convert base58 private key to keypair
        let private_key_bytes = bs58::decode(keypair_string)
            .into_vec()
            .map_err(|e| anyhow!("Invalid base58 private key: {:?}", e))?;

        Keypair::from_bytes(&private_key_bytes)
            .map_err(|e| anyhow!("Failed to create keypair: {}", e))
    } else {
        Err(anyhow!(
            "SOLANA_PRIVATE_KEY environment variable not found. It is required."
        ))
    }
}

async fn create_order_executor(
    config: &SniperTradeServerConfig,
    registry: &Registry,
    keypair: &Keypair,
) -> Result<Arc<dyn OrderExecutor + Send + Sync>> {
    // Get simulation mode
    let simulation_mode = parse_simulation_mode(config.execution.simulation_mode.as_deref());
    let simulation_mode_str = match simulation_mode {
        SimulationMode::Pure => "pure simulation",
        SimulationMode::RpcBased => "RPC-based simulation",
        SimulationMode::Disabled => "real trading",
    };

    // Get execution service type
    let execution_service = config
        .execution
        .execution_service
        .as_deref()
        .unwrap_or("txn_maker");

    info!("Using {} with {}", execution_service, simulation_mode_str);

    // Get RPC URL from config or environment variable
    let rpc_url = config
        .execution
        .rpc_url
        .clone()
        .or_else(|| env::var("RPC_URL").ok())
        .ok_or(anyhow::anyhow!("RPC_URL environment variable required"))?;

    // Start building the executor
    // Reconstruct Keypair from bytes because Keypair is not Clone
    // and the builder needs an owned Keypair.
    let builder_keypair = Keypair::from_bytes(&keypair.to_bytes())
        .map_err(|e| anyhow::anyhow!("Failed to reconstruct keypair for builder: {}", e))?;
    let mut builder = SolanaOrderExecutorBuilder::new(
        builder_keypair, // Pass the reconstructed owned Keypair
        rpc_url,
    )
    .with_simulation_mode(simulation_mode)
    .with_simulation_slippage(
        config.execution.simulated_buy_slippage,
        config.execution.simulated_sell_slippage,
    )
    .skip_simulation_when_sell(true) // Keep sells always skipping simulation
    .with_skip_simulation_for_buy(config.execution.skip_simulation_for_buy.unwrap_or(true))
    .with_transaction_submitter_type(config.execution.transaction_submitter_type.clone());

    // Configure confirmation timeout
    if let Some(timeout_secs) = config.execution.confirmation_timeout_seconds {
        builder = builder.with_confirmation_timeout(Some(timeout_secs));
    }

    if let Some(max_trades) = config.position.max_real_trades {
        builder = builder.with_max_real_trades(max_trades);
    }

    // Get real trade slippage values or default to simulation values
    let real_buy_slippage = config
        .execution
        .real_buy_slippage
        .unwrap_or(config.execution.simulated_buy_slippage);
    let real_sell_slippage = config
        .execution
        .real_sell_slippage
        .unwrap_or(config.execution.simulated_sell_slippage);

    builder = builder.with_slippage(real_buy_slippage, real_sell_slippage);

    // Configure compute unit price if provided
    if let Some(compute_unit_price) = config.execution.compute_unit_price {
        builder = builder.with_compute_unit_price(compute_unit_price);
    }

    // Configure Jito tips if provided
    if let Some(jito_buy_tip) = config.execution.jito_buy_tip {
        builder = builder.with_jito_buy_tip(jito_buy_tip);
    }
    if let Some(jito_sell_tip) = config.execution.jito_sell_tip {
        builder = builder.with_jito_sell_tip(jito_sell_tip);
    }

    // Configure Bloxroute tip if provided
    if let Some(bloxroute_tip) = config.execution.bloxroute_tip {
        builder = builder.with_bloxroute_tip(bloxroute_tip);
    }

    // Configure ZeroSlot tip if provided
    if let Some(zeroslot_tip) = config.execution.zeroslot_tip {
        builder = builder.with_zeroslot_tip(zeroslot_tip);
    }

    // Configure max slot latency if provided
    if let Some(max_slot_latency) = config.execution.max_slot_latency {
        builder = builder.with_max_slot_latency(max_slot_latency);
    }

    // Configure Jito/Bloxroute specific settings
    builder = builder.with_jito_config(
        config.execution.jito_block_engine_url.clone(),
        config.execution.jito_api_key.clone(),
    );
    builder =
        builder.with_jito_metrics(JitoMetrics::new(&registry).context("create jito metrics")?);
    builder = builder.with_bloxroute_config(
        config.execution.bloxroute_api_url.clone(),
        config.execution.bloxroute_auth_header.clone(),
    );
    builder = builder.with_zeroslot_config(
        config.execution.zeroslot_api_url.clone(),
        config.execution.zeroslot_api_key.clone(),
    );

    // Configure Redis transaction retriever if enabled
    if config.execution.enable_tx_confirmation_from_redis {
        let redis_tx_key_prefix =
            config
                .execution
                .redis_tx_key_prefix
                .clone()
                .ok_or(anyhow::anyhow!(
                    "redis_tx_key_prefix is required when enable_tx_confirmation_from_redis is true"
                ))?;

        // Use the redis_url from RedisConfig, not ExecutionConfig
        builder = builder.with_redis_tx_retriever(&config.redis.redis_url, &redis_tx_key_prefix);
    }

    // Configure Leader Monitor
    let bad_validators_set = config
        .execution
        .bad_leader_validators
        .as_ref()
        .map(|validators| {
            validators
                .iter()
                .map(|s| {
                    s.parse::<Pubkey>()
                        .with_context(|| format!("Invalid bad_leader_validator pubkey: {}", s))
                })
                .collect::<Result<HashSet<Pubkey>>>()
        })
        .transpose()?; // Convert Option<Result<HashSet>> to Result<Option<HashSet>>

    builder = builder.with_leader_monitor_config(
        bad_validators_set,
        config.execution.leader_monitor_refresh_interval_secs,
    );

    // Configure transaction constructor based on service type
    match execution_service {
        "txn_maker" => {
            let txn_maker_url = config
                .execution
                .txn_maker_url
                .clone()
                .ok_or(anyhow::anyhow!(
                    "txn_maker_url required in config for txn_maker service"
                ))?;

            let compute_unit_limit = config.execution.compute_unit_limit.unwrap_or(1400000);
            builder = builder.with_txn_maker(txn_maker_url, compute_unit_limit);
        }
        other => {
            return Err(anyhow::anyhow!(
                "Unsupported execution service: '{}'. Only 'txn_maker' is currently supported",
                other
            ));
        }
    }

    // Build the executor
    let executor = builder.build(registry).await?;
    Ok(Arc::new(executor))
}

fn parse_simulation_mode(mode_str: Option<&str>) -> SimulationMode {
    match mode_str {
        Some("pure") => SimulationMode::Pure,
        Some("disabled") => SimulationMode::Disabled,
        _ => SimulationMode::RpcBased, // Default to RpcBased if not specified or not recognized
    }
}

async fn create_blacklist_service(
    config: &SniperTradeServerConfig,
) -> Result<Arc<dyn BlacklistService>> {
    if let Some(redis_config) = &config.redis_blacklist {
        info!("Using Redis blacklist service");
        let redis_service = RedisBlacklistService::new(
            &redis_config.redis_url,
            redis_config.key_prefix.clone(),
            redis_config.ttl_seconds,
        )
        .await
        .context("Failed to create Redis blacklist service")?;

        Ok(Arc::new(redis_service))
    } else {
        info!("Using in-memory blacklist service");
        Ok(Arc::new(InMemoryBlacklistService::new()))
    }
}

fn create_signal_generators(
    config: &SniperTradeServerConfig,
    registry: &Registry,
    wallet_service: Arc<WalletService>,
    blacklist_service: Arc<dyn BlacklistService>,
) -> Result<Vec<Box<dyn SignalGenerator>>> {
    info!(
        max_sol_amount = ?config.sniper.max_buy_sol_amount_from_wallet,
        max_market_cap = ?config.sniper.max_market_cap_threshold,
        min_market_cap = ?config.sniper.min_market_cap_threshold,
        "Creating sniper signal generator"
    );
    let max_sol_amount = config.sniper.max_buy_sol_amount_from_wallet;
    let max_market_cap = config.sniper.max_market_cap_threshold;
    let min_market_cap = config.sniper.min_market_cap_threshold;
    let sniper_generator = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        registry,
        max_sol_amount,
        max_market_cap,
        min_market_cap,
    )?;

    Ok(vec![Box::new(sniper_generator)])
}

pub fn start_metrics_server(registry: Registry, port: Option<u16>) -> JoinHandle<()> {
    let metrics_route = warp::path!("metrics").and_then(move || {
        let registry = registry.clone();
        async move {
            let mut buffer = Vec::new();
            let encoder = prometheus::TextEncoder::new();
            encoder.encode(&registry.gather(), &mut buffer).unwrap();
            Ok::<_, warp::Rejection>(String::from_utf8(buffer).unwrap())
        }
    });

    let metrics_port = port.unwrap_or_else(|| {
        std::env::var("METRICS_PORT")
            .map(|p| p.parse::<u16>().expect("Invalid METRICS_PORT"))
            .unwrap_or(9091)
    });

    tokio::spawn(warp::serve(metrics_route).run(([0, 0, 0, 0], metrics_port)))
}
