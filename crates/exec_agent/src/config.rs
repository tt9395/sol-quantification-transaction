use std::{fs::File, io::Read, path::Path};

use anyhow::Result;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RedisConfig {
    pub redis_url: String,
    pub queue_key: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RedisBlacklistConfig {
    pub redis_url: String,
    pub key_prefix: String,
    pub ttl_seconds: u64, // TTL for blacklisted addresses in seconds
}

#[derive(Debug, Deserialize)]
pub struct ExecutionConfig {
    pub rpc_url: Option<String>,
    pub simulated_buy_slippage: f64,
    pub simulated_sell_slippage: f64,
    pub real_buy_slippage: Option<f64>,
    pub real_sell_slippage: Option<f64>,
    pub txn_maker_url: Option<String>,
    pub compute_unit_price: Option<u64>,
    pub compute_unit_limit: Option<u32>,

    // --- Jito Specific ---
    pub jito_block_engine_url: Option<String>,
    pub jito_api_key: Option<String>,
    pub jito_buy_tip: Option<u64>, // Optional tip in lamports for Jito BUY bundles
    pub jito_sell_tip: Option<u64>, // Optional tip in lamports for Jito SELL bundles

    // --- Bloxroute Specific ---
    pub bloxroute_api_url: Option<String>, // e.g., "https://ny.solana.dex.blxrbdn.com"
    pub bloxroute_auth_header: Option<String>, // Authorization header value
    pub bloxroute_tip: Option<u64>,        // Optional tip in lamports for Bloxroute transactions

    // --- ZeroSlot Specific ---
    pub zeroslot_api_url: Option<String>, // e.g., "http://ny.0slot.trade"
    pub zeroslot_api_key: Option<String>, // API key for 0slot
    pub zeroslot_tip: Option<u64>,        // Optional tip in lamports for zeroslot transactions

    // --- General Execution Flow ---
    pub max_slot_latency: Option<u64>, // land the buy order within this slot latency or fail
    pub execution_service: Option<String>, // only "txn_maker" is supported
    pub transaction_submitter_type: Option<String>, // How to submit tx: "rpc" (default), "jito", "bloxroute", "zeroslot"
    pub simulation_mode: Option<String>,            // "pure", "rpc_based", or "disabled"
    pub enable_tx_confirmation_from_redis: bool,
    pub skip_simulation_for_buy: Option<bool>, // Control if simulation is skipped for buy orders. Simulation for sell orders is always skipped.
    pub redis_tx_key_prefix: Option<String>,
    pub confirmation_timeout_seconds: Option<u64>, // Transaction confirmation timeout in seconds

    // --- Leader Monitor ---
    pub bad_leader_validators: Option<Vec<String>>, // List of validator pubkeys to avoid
    pub leader_monitor_refresh_interval_secs: Option<u64>, // Refresh interval for the leader monitor cache
}

#[derive(Debug, Deserialize, Clone)]
pub struct WalletServiceConfig {
    pub enabled: bool,
    pub url: String,
    pub fetch_interval_seconds: u64,
    pub request_limit: Option<usize>, // Max wallets to request per call
    pub ttl: Option<u64>,             // TTL in hours for wallet search results
    pub slots: Option<u64>, // The holding period in slots to search for relevant wallets, valid values are 3 or 20, if not set, server will use the default value of 3
    pub method: Option<String>, // Override the API method name
    pub prediction_threshold: Option<f64>, // Prediction threshold value between 0.0 and 1.0
}

#[derive(Debug, Deserialize)]
pub struct SniperTradeServerConfig {
    pub notifier: NotifierConfig,
    pub position: PositionConfig,
    pub sniper: SniperConfig,
    pub redis: RedisConfig,
    pub position_closer: Option<PositionCloserConfig>,
    pub wallet_service: Option<WalletServiceConfig>,
    pub execution: ExecutionConfig,
    pub metrics_port: Option<u16>,
    pub redis_blacklist: Option<RedisBlacklistConfig>,
}

#[derive(Debug, Deserialize)]
pub struct NotifierConfig {
    pub type_name: String, // "console" or "telegram"
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_ids: Option<Vec<String>>,
    pub enable_signal_notifications: Option<bool>, // Controls whether to send sniper signal notifications
    pub enable_position_notifications: Option<bool>, // Controls whether to send position notifications
}

#[derive(Debug, Deserialize)]
pub struct PositionConfig {
    pub initial_sol_balance: f64,
    pub trade_amount_sol: f64,
    pub max_holding_period_seconds: u64,
    pub take_profit_threshold: f64, // e.g., 0.2 for 20%
    pub stop_loss_threshold: f64,   // e.g., 0.1 for 10%
    pub max_real_trades: Option<u32>,
    pub max_open_positions: u32, // Maximum number of positions that can be open simultaneously
    pub max_sell_failures: Option<u32>, // Max sell confirmation failures before stopping retries
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct PositionCloserConfig {
    pub enabled: bool,
    pub check_interval_seconds: u64,
    pub position_age_threshold_slots: u64,
    pub rpc_commitment_level: Option<String>, // "confirmed", "finalized"
    pub only_pumpfun_tokens: Option<bool>,    // Only process PumpFun tokens (ending with "pump")
}

// Implement default for PositionCloserConfig
impl Default for PositionCloserConfig {
    fn default() -> Self {
        Self {
            enabled: false,                                      // Disabled by default
            check_interval_seconds: 1,                           // check every second
            position_age_threshold_slots: 5,                     // Default age threshold
            rpc_commitment_level: Some("confirmed".to_string()), // Default to confirmed
            only_pumpfun_tokens: Some(false),                    // Process all tokens by default
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SniperConfig {
    pub watched_wallets: Option<Vec<String>>,
    pub max_buy_sol_amount_from_wallet: Option<f64>, // Maximum SOL from the leader wallet in its buy order
    pub max_market_cap_threshold: Option<f64>, // Maximum market cap in SOL for tokens to generate signals
    pub min_market_cap_threshold: Option<f64>, // Minimum market cap in SOL for tokens to generate signals
}

impl SniperTradeServerConfig {
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        let config: Self = serde_yaml::from_str(&contents)?;
        Ok(config)
    }
}
