use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::Result;
use async_trait::async_trait;
use prometheus::Registry;
use tracing::{info, warn};
use trade_server::{
    domain::SystemEvent,
    position::PositionEvent,
    signal::{SignalGenerator, TradableSignal},
};
use trading_types::TokenEvent;

use crate::{
    blacklist_service::BlacklistService,
    metrics::{MetricsError, SniperSignalGeneratorMetrics},
    signal::SniperSignal,
    wallet_performance::WalletPerformance,
    wallet_service::WalletService,
};

struct SniperSignalGeneratorState {
    // Map signal_id to the wallet address that generated it
    signal_to_wallet: HashMap<String, String>,
    // Map wallet address to its performance metrics
    wallet_performance: HashMap<String, WalletPerformance>,
}

pub struct SniperSignalGenerator {
    wallet_service: Arc<WalletService>,
    blacklist_service: Arc<dyn BlacklistService>,
    metrics: Option<SniperSignalGeneratorMetrics>,
    state: Mutex<SniperSignalGeneratorState>,
    max_wallet_buy_sol_amount: Option<f64>,
    max_market_cap_threshold: Option<f64>,
    min_market_cap_threshold: Option<f64>,
}

impl SniperSignalGenerator {
    pub fn new(
        wallet_service: Arc<WalletService>,
        blacklist_service: Arc<dyn BlacklistService>,
        registry: &Registry,
        max_wallet_buy_sol_amount: Option<f64>,
        max_market_cap_threshold: Option<f64>,
        min_market_cap_threshold: Option<f64>,
    ) -> Result<Self, MetricsError> {
        info!("Creating SniperSignalGenerator using provided WalletService");

        let metrics = SniperSignalGeneratorMetrics::new(registry)?;

        let initial_state = SniperSignalGeneratorState {
            signal_to_wallet: HashMap::new(),
            wallet_performance: HashMap::new(),
        };

        Ok(Self {
            wallet_service,
            blacklist_service,
            metrics: Some(metrics),
            state: Mutex::new(initial_state),
            max_wallet_buy_sol_amount,
            max_market_cap_threshold,
            min_market_cap_threshold,
        })
    }

    fn is_watched(&self, trader_public_key: &str) -> bool {
        self.wallet_service.is_wallet_watched(trader_public_key)
    }

    #[cfg(test)]
    /// Allows tests to inspect the wallet performance state.
    pub fn get_wallet_performance(&self, wallet_address: &str) -> Option<WalletPerformance> {
        let state = self.state.lock().unwrap();
        state.wallet_performance.get(wallet_address).cloned()
    }
}

#[async_trait]
impl SignalGenerator for SniperSignalGenerator {
    async fn generate_signal(
        &mut self,
        event: &SystemEvent,
    ) -> Result<Vec<Box<dyn TradableSignal>>> {
        let mut signals_to_emit: Vec<Box<dyn TradableSignal>> = Vec::new();

        match event {
            SystemEvent::Token(TokenEvent::Buy(trade_event)) => {
                let trader_key = &trade_event.base().trader_public_key;

                // 1. Check if wallet is watched
                // 2. Check if wallet is blacklisted
                let is_blacklisted = self
                    .blacklist_service
                    .is_blacklisted(trader_key)
                    .await
                    .unwrap_or(false); // Default to false if check fails

                if self.is_watched(trader_key) && !is_blacklisted {
                    // Only process if we can get a spot price
                    if let Some(price) = trade_event.spot_price() {
                        tracing::info!(
                            trader_public_key = trader_key.as_str(),
                            mint = trade_event.base_token_mint(),
                            "Detected buy from watched, non-blacklisted wallet",
                        );

                        // Create a sniper signal
                        let signal = SniperSignal::new(
                            trade_event.base().timestamp,
                            trader_key.clone(),
                            trade_event.base_token_mint().to_string(),
                            price,
                            trade_event.clone(),
                            trade_event.base().slot,
                        );

                        // 3. Filter out signals with SOL amount greater than threshold (e.g., 7 SOL)
                        if let Some(max_sol_amount) = self.max_wallet_buy_sol_amount {
                            if signal.sol_amount > max_sol_amount {
                            tracing::info!(
                                trader_public_key = trader_key.as_str(),
                                mint = trade_event.base_token_mint(),
                                sol_amount = signal.sol_amount,
                                max_sol_amount = max_sol_amount,
                                "Discarding signal: SOL amount exceeds threshold"
                            );

                                // Update metrics if available
                                if let Some(metrics) = &self.metrics {
                                    metrics
                                        .signals_generated
                                        .with_label_values(&["discarded_large_amount"])
                                        .inc();
                                }

                                return Ok(signals_to_emit);
                            }
                        }

                        // 4. Filter out signals for tokens with market cap exceeding threshold
                        if let Some(max_market_cap_sol) = self.max_market_cap_threshold {
                            // Get market cap directly from trade event (in lamports)
                            if let Some(market_cap_lamports) = trade_event.market_cap_vsol() {
                                // Convert lamports to SOL (1 SOL = 1_000_000_000 lamports)
                                let market_cap_sol = market_cap_lamports / 1_000_000_000.0;

                                if market_cap_sol > max_market_cap_sol {
                                tracing::info!(
                                    trader_public_key = trader_key.as_str(),
                                    mint = trade_event.base_token_mint(),
                                    market_cap_sol,
                                    max_market_cap_sol,
                                    "Discarding signal: Market cap exceeds threshold"
                                );

                                    // Update metrics if available
                                    if let Some(metrics) = &self.metrics {
                                        metrics
                                            .signals_generated
                                            .with_label_values(&["discarded_large_market_cap"])
                                            .inc();
                                    }

                                    return Ok(signals_to_emit);
                                }
                            }
                        }

                        // 5. Filter out signals for tokens with market cap below threshold
                        if let Some(min_market_cap_sol) = self.min_market_cap_threshold {
                        // Get market cap directly from trade event (in lamports)
                        if let Some(market_cap_lamports) = trade_event.market_cap_vsol() {
                            // Convert lamports to SOL (1 SOL = 1_000_000_000 lamports)
                            let market_cap_sol = market_cap_lamports / 1_000_000_000.0;

                            if market_cap_sol < min_market_cap_sol {
                                tracing::info!(
                                    trader_public_key = trader_key.as_str(),
                                    mint = trade_event.base_token_mint(),
                                    market_cap_sol,
                                    min_market_cap_sol,
                                    "Discarding signal: Market cap below threshold"
                                );

                                    // Update metrics if available
                                    if let Some(metrics) = &self.metrics {
                                        metrics
                                            .signals_generated
                                            .with_label_values(&["discarded_small_market_cap"])
                                            .inc();
                                    }

                                    return Ok(signals_to_emit);
                                }
                            }
                        }

                        // Update metrics if available
                        if let Some(metrics) = &self.metrics {
                            metrics
                                .signals_generated
                                .with_label_values(&["success"])
                                .inc();
                        }

                        let wallet_address = signal.wallet_address.clone();
                        let signal_id = signal.signal_id().to_string();
                        {
                            let mut state = self.state.lock().unwrap();
                            state.signal_to_wallet.insert(signal_id, wallet_address);
                        }

                        signals_to_emit.push(Box::new(signal));
                    } // Close if let Some(price) block
                } else if self.is_watched(trader_key) {
                    // Wallet is watched but blacklisted
                    warn!(
                        trader_public_key = trader_key.as_str(),
                        mint = trade_event.base_token_mint(),
                        "Detected buy from watched wallet, but wallet is blacklisted. Discarding signal.",
                    );
                    // Update metrics if available
                    if let Some(metrics) = &self.metrics {
                        metrics
                            .signals_generated
                            .with_label_values(&["discarded_blacklisted"]) // Add a new label value
                            .inc();
                    }
                }
            }
            SystemEvent::Position(PositionEvent::PositionClosed {
                signal_id: Some(closed_signal_id),
                pnl_pct,
                ..
            }) => {
                // First, remove the signal and update performance within the lock scope
                let (wallet_address_opt, should_blacklist) = {
                    let mut state = self.state.lock().unwrap();
                    if let Some(wallet_address) = state.signal_to_wallet.remove(closed_signal_id) {
                        let performance = state
                            .wallet_performance
                            .entry(wallet_address.clone())
                            .or_default();
                        // Call updated record_trade with pnl_pct (unwrap the Option)
                        if let Some(pnl) = pnl_pct {
                            performance.record_trade(*pnl);
                        }

                        info!(
                            wallet_address = wallet_address,
                            signal_id = closed_signal_id,
                            pnl_pct,
                            total_trades = performance.total_trades,
                            winning_trades = performance.winning_trades,
                            current_win_rate = performance.win_rate(),
                            max_single_loss_pct = performance.max_single_loss_pct,
                            current_consecutive_losses = performance.current_consecutive_losses,
                            "Updated wallet performance after trade closure."
                        );

                        // Check blacklist conditions AFTER updating performance
                        let should_blacklist =
                            // Condition 1: Single large loss > 15%
                            pnl_pct.map_or(false, |pnl| pnl < -15.0) ||
                            // Condition 2: 2 or more consecutive losses
                            performance.current_consecutive_losses >= 2;

                        (Some(wallet_address), should_blacklist)
                    } else {
                        (None, false)
                    }
                }; // Lock is dropped here

                // Now handle blacklisting outside the lock scope
                if let Some(wallet_address) = wallet_address_opt {
                    if should_blacklist {
                        warn!(
                            wallet_address = wallet_address,
                            pnl_pct, "Wallet meets blacklist criteria. Adding to blacklist."
                        );
                        let _ = self
                            .blacklist_service
                            .add_to_blacklist(wallet_address)
                            .await;
                        // Update metrics if available
                        if let Some(metrics) = &self.metrics {
                            metrics.wallets_blacklisted.inc();
                        }
                    }
                }
            }
            _ => {}
        }

        Ok(signals_to_emit)
    }
}
