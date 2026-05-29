use std::{collections::HashMap, sync::Mutex};

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine};
use prometheus::Registry;
use serde::{Deserialize, Serialize};
use solana_sdk::{message::VersionedMessage, pubkey::Pubkey};
use tracing::{debug, info, instrument};

use super::TransactionConstructor;
use crate::{
    execution::{
        order::{Order, OrderType},
        tx_constructor::metrics::TxnMakerMetrics,
    },
    signal::TradableSignal,
};

const LAMPORTS_PER_SOL: f64 = 1_000_000_000.0;
const PUMPFUN_TOKEN_MULTIPLIER: f64 = 1_000_000.0;

pub struct TxnMakerTransactionConstructor {
    server_url: String,
    client: reqwest::Client,
    signer_pubkey: solana_sdk::pubkey::Pubkey,
    buy_slippage: f64,  // Used as max_or_min percentage for buys
    sell_slippage: f64, // Used as max_or_min percentage for sells
    compute_unit_price: u64,
    compute_unit_limit: u32,
    jito_buy_tip: Option<u64>,  // Tip for buy transactions
    jito_sell_tip: Option<u64>, // Tip for sell transactions
    blxr_tip: Option<u64>,
    zeroslot_tip: Option<u64>,
    metrics: TxnMakerMetrics,
    creator_cache: Mutex<HashMap<String, Option<Pubkey>>>, // Cache for creators by mint
}

impl TxnMakerTransactionConstructor {
    pub fn new(
        server_url: impl Into<String>,
        signer_pubkey: solana_sdk::pubkey::Pubkey,
        buy_slippage: f64,
        sell_slippage: f64,
        compute_unit_price: u64,
        compute_unit_limit: u32,
        jito_buy_tip: Option<u64>,
        jito_sell_tip: Option<u64>,
        blxr_tip: Option<u64>,
        zeroslot_tip: Option<u64>,
        registry: &Registry,
    ) -> Result<Self> {
        let server_url_str = server_url.into();
        tracing::info!(
            server_url = server_url_str.as_str(),
            signer_pubkey = signer_pubkey.to_string().as_str(),
            buy_slippage,
            sell_slippage,
            compute_unit_price,
            compute_unit_limit,
            jito_buy_tip,
            jito_sell_tip,
            blxr_tip,
            zeroslot_tip,
            "Creating TxnMakerTransactionConstructor"
        );
        Ok(Self {
            metrics: TxnMakerMetrics::new(registry).context("Failed to create TxnMaker metrics")?,
            server_url: server_url_str,
            client: reqwest::Client::new(),
            signer_pubkey,
            buy_slippage,
            sell_slippage,
            compute_unit_price,
            compute_unit_limit,
            jito_buy_tip,
            jito_sell_tip,
            blxr_tip,
            zeroslot_tip,
            creator_cache: Mutex::new(HashMap::new()),
        })
    }

    // cache signal info
    pub fn cache_signal(&self, signal: &dyn TradableSignal) {
        if let Some(mint) = signal.get_mint() {
            let creator = signal.get_creator();

            let mut cache = self.creator_cache.lock().unwrap();
            cache.insert(mint.to_string(), creator);

            if let Some(creator_pubkey) = creator {
                tracing::info!(
                    mint = mint,
                    creator = creator_pubkey.to_string(),
                    "Cached creator for mint"
                );
            }
        }
    }

    fn get_creator_for_mint(&self, mint: &str) -> Option<Pubkey> {
        if let Ok(cache) = self.creator_cache.lock() {
            if let Some(creator) = cache.get(mint).cloned().flatten() {
                // Check if the creator is the "bad" creator (all 1's)
                // This special creator is used for tokens created prior to pumpfun's upgrade.
                // Using "11111111111111111111111111111111" causes sell failure.
                if creator.to_string() == "11111111111111111111111111111111" {
                    tracing::info!(
                        ?mint,
                        creator = creator.to_string(),
                        "Invalid creator for mint"
                    );
                    return None;
                }
                return Some(creator);
            }
        }
        None
    }

    fn create_txn_maker_request(
        &self,
        order: &Order,
        no_later_than_slot: Option<u64>,
        _log_str: Option<String>,
    ) -> Result<TxnMakerRequest> {
        let (is_buy, amount, max_or_min) = match &order.order_type {
            OrderType::Buy { sol_amount } => {
                // Convert SOL amount to lamports
                let sol_amount_lamports = sol_amount * LAMPORTS_PER_SOL;
                let price = order
                    .price
                    .ok_or_else(|| anyhow::anyhow!("Order price must be set for buy orders"))?;
                // order.price is in lamports per token, so token_amount = SOL in lamports / price in lamports per token
                let token_amount = sol_amount_lamports / price;

                // Apply slippage to SOL amount (max_or_min is min SOL in lamports willing to spend)
                let slippage_factor = 1.0 + self.buy_slippage; // For buys, max SOL willing to spend
                let max_sol_lamports = (sol_amount_lamports * slippage_factor) as u64;

                tracing::info!(
                    sol_amount = sol_amount,
                    sol_amount_lamports = sol_amount_lamports,
                    price = order.price,
                    token_amount = token_amount,
                    slippage_factor = slippage_factor,
                    max_sol_lamports = max_sol_lamports,
                    "Calculated amounts for buy order"
                );

                (true, token_amount as u64, max_sol_lamports)
            }
            OrderType::Sell {
                token_amount,
                clear_position: _,
            } => {
                // Calculate expected SOL output in lamports.
                //
                // If the order.price is None, it means we are
                // handling an orphan on-chain position. We just want
                // to clear this position asap. Setting the price to 0
                // effectively means we accept any slippage. This is
                // usually OK for sell orders.
                let sol_amount_lamports = token_amount * order.price.unwrap_or(0.0);

                // Convert token amount from standard units to base units.
                let token_amount_base = token_amount * PUMPFUN_TOKEN_MULTIPLIER;

                // Apply slippage to SOL amount (max_or_min is min SOL in lamports to receive)
                let slippage_factor = 1.0 - self.sell_slippage; // For sells, min SOL to receive
                let min_sol_lamports = (sol_amount_lamports * slippage_factor) as u64;

                tracing::info!(
                    token_amount_standard = token_amount,
                    token_amount_base = token_amount_base,
                    price = order.price,
                    sol_amount_lamports = sol_amount_lamports,
                    slippage_factor = slippage_factor,
                    min_sol_lamports = min_sol_lamports,
                    "Calculated amounts for sell order"
                );

                (false, token_amount_base as u64, min_sol_lamports)
            }
        };

        // Get creator from cache by mint
        let creator = self
            .get_creator_for_mint(&order.mint)
            .map(|pubkey| pubkey.to_string());

        tracing::debug!(
            signer = self.signer_pubkey.to_string().as_str(),
            is_buy = is_buy,
            mint = order.mint.as_str(),
            amount = amount,
            max_or_min = max_or_min,
            compute_unit_price = self.compute_unit_price,
            compute_unit_limit = self.compute_unit_limit,
            creator = creator.as_deref().unwrap_or("none"),
            "Creating TxnMaker request"
        );

        let selected_jito_tip = if is_buy {
            self.jito_buy_tip
        } else {
            self.jito_sell_tip
        };

        Ok(TxnMakerRequest {
            meta: RequestMeta {
                signer: self.signer_pubkey.to_string(),
                payer: self.signer_pubkey.to_string(),
                compute_unit_px: Some(self.compute_unit_price),
                compute_unit_limit: Some(self.compute_unit_limit),
                jito_tip: selected_jito_tip,
                blxr_tip: self.blxr_tip,
                zeroslot_tip: self.zeroslot_tip,
                log_str: None, // TODO: temporarily disable. it costs too much CU.
            },
            mint: order.mint.clone(),
            is_buy,
            amount,
            max_or_min,
            no_later_than: no_later_than_slot,
            creator,
        })
    }

    async fn send_txn_maker_request(&self, request: &TxnMakerRequest) -> Result<TxnMakerResponse> {
        let timer = self.metrics.request_latency_milliseconds.start_timer();

        let response = self
            .client
            .post(format!("{}/pfun_swap", self.server_url))
            .json(request)
            .send()
            .await;

        timer.observe_duration();

        let response = response?;
        let response_text = response.text().await?;
        debug!(
            response_text = response_text.as_str(),
            "Received TxnMaker response text"
        );

        let parsed_response: TxnMakerResponse = serde_json::from_str(&response_text)
            .map_err(|e| anyhow!("Failed to parse TxnMaker response: {:?}", e))?;

        if parsed_response.error.is_some() {
            self.metrics
                .requests_total
                .with_label_values(&["failure_api"])
                .inc();
        } else if parsed_response.encoded64.is_none() {
            self.metrics
                .requests_total
                .with_label_values(&["failure_malformed"])
                .inc();
        } else {
            self.metrics
                .requests_total
                .with_label_values(&["success"])
                .inc();
        }

        Ok(parsed_response)
    }
}

#[async_trait]
impl TransactionConstructor for TxnMakerTransactionConstructor {
    fn cache_signal(&self, signal: &dyn TradableSignal) {
        self.cache_signal(signal);
    }
    #[instrument(skip(self), level = "info")]
    async fn construct_transaction(
        &self,
        order: &Order,
        no_later_than_slot: Option<u64>,
        log_str: Option<String>,
    ) -> Result<VersionedMessage> {
        let request = self.create_txn_maker_request(order, no_later_than_slot, log_str)?;

        // Log the request details
        tracing::debug!(
            signer = self.signer_pubkey.to_string().as_str(),
            is_buy = request.is_buy,
            mint = request.mint.as_str(),
            amount = request.amount,
            max_or_min = request.max_or_min,
            compute_unit_price = self.compute_unit_price,
            compute_unit_limit = self.compute_unit_limit,
            "Constructing transaction"
        );

        info!(
            request = ?serde_json::to_value(&request)?,
            "Sending request to TxnMaker service"
        );

        let response = self.send_txn_maker_request(&request).await?;

        if let Some(error) = response.error {
            return Err(anyhow!("TxnMaker error: {}", error));
        }

        let encoded64 = response
            .encoded64
            .ok_or_else(|| anyhow!("TxnMaker response missing encoded transaction data"))?;

        let decoded = general_purpose::STANDARD
            .decode(&encoded64)
            .context("Failed to decode base64-encoded transaction")?;

        bincode::deserialize::<VersionedMessage>(&decoded)
            .context("Failed to deserialize transaction message")
    }
}

#[derive(Debug, Serialize)]
struct RequestMeta {
    signer: String,
    payer: String,
    #[serde(rename = "computeUnitPx")]
    compute_unit_px: Option<u64>,
    #[serde(rename = "computeUnitLimit")]
    compute_unit_limit: Option<u32>,
    #[serde(rename = "jitoTip")]
    jito_tip: Option<u64>,
    #[serde(rename = "blxrTip")]
    blxr_tip: Option<u64>,
    #[serde(rename = "zslotTip")]
    zeroslot_tip: Option<u64>,
    #[serde(rename = "logStr", skip_serializing_if = "Option::is_none")]
    log_str: Option<String>,
}

#[derive(Debug, Serialize)]
struct TxnMakerRequest {
    #[serde(flatten)]
    meta: RequestMeta,
    mint: String,
    #[serde(rename = "isBuy")]
    is_buy: bool,
    #[serde(rename = "inAmount")]
    amount: u64,
    #[serde(rename = "maxOrMin")]
    max_or_min: u64,
    #[serde(rename = "noLaterThan", skip_serializing_if = "Option::is_none")]
    no_later_than: Option<u64>,
    #[serde(rename = "creatorWallet", skip_serializing_if = "Option::is_none")]
    creator: Option<String>, // Add creator field
}

#[derive(Debug, Deserialize)]
struct TxnMakerResponse {
    #[serde(rename = "encoded64")]
    encoded64: Option<String>,
    error: Option<String>,
}
