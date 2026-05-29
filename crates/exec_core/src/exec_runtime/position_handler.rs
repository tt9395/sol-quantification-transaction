use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Utc};
use tokio::spawn;
use tracing::{debug, error, info, instrument, warn};

use crate::{
    domain::{PositionClosedNotification, PositionCreatedNotification, SystemEvent, TimerEvent},
    event_coordinator::EventCoordinator,
    execution::{ExecutionEvent, Order, OrderExecutor, OrderStatus, OrderType},
    notifier::Notifier,
    position::{PositionError, PositionEvent, PositionManager},
    signal::TradableSignal,
    exec_runtime::TradeServerMetrics,
};

#[derive(Clone)]
pub struct PositionHandler {
    position_manager: Arc<dyn PositionManager>,
    order_executor: Arc<dyn OrderExecutor + Send + Sync>,
    signal_notifier: Arc<dyn Notifier>,
    event_coordinator: Arc<dyn EventCoordinator>,
    pnl_threshold: f64,
    stop_loss_threshold: f64,
    metrics: Option<Arc<TradeServerMetrics>>,
    max_sell_failures: u32, // Maximum allowed sell confirmation failures
}

impl PositionHandler {
    pub fn new(
        position_manager: Arc<dyn PositionManager>,
        order_executor: Arc<dyn OrderExecutor + Send + Sync>,
        signal_notifier: Arc<dyn Notifier>,
        event_coordinator: Arc<dyn EventCoordinator>,
        pnl_threshold: f64,
        stop_loss_threshold: f64,
        metrics: Option<Arc<TradeServerMetrics>>,
        max_sell_failures: u32,
    ) -> Self {
        tracing::info!(
            pnl_threshold,
            stop_loss_threshold,
            max_sell_failures,
            "Creating PositionHandler",
        );
        Self {
            position_manager,
            order_executor,
            signal_notifier,
            event_coordinator,
            pnl_threshold,
            stop_loss_threshold,
            metrics,
            max_sell_failures,
        }
    }

    #[instrument(skip(self), level = "trace")]
    pub async fn handle_position_event(&self, event: &PositionEvent) -> Result<()> {
        match event {
            PositionEvent::PositionCreated(position) => {
                info!(
                    position = ?position,
                    "Handling position creation"
                );
                // Create notification
                let notification = PositionCreatedNotification {
                    mint: position.mint.clone(),
                    amount: position.amount,
                    entry_price: position.entry_price,
                    entry_time: position.entry_time,
                };

                // Notify using the signal notifier in async task
                let notifier = self.signal_notifier.clone();
                tokio::spawn(async move {
                    if let Err(e) = notifier.notify(&notification).await {
                        error!(
                            error = ?e,
                            "Failed to notify position creation",
                        );
                    } else {
                        tracing::debug!("Notified position creation");
                    }
                });
                self.update_position_metrics().await;
            }
            PositionEvent::PositionClosed {
                position,
                realized_pnl_sol,
                pnl_pct,
                holding_period,
                signal_id,
            } => {
                info!(
                    position = ?position,
                    realized_pnl_sol = realized_pnl_sol,
                    pnl_pct = pnl_pct,
                    holding_period = ?holding_period,
                    signal_id,
                    "Handling position closure"
                );
                // Create notification
                let notification = PositionClosedNotification {
                    mint: position.mint.clone(),
                    realized_pnl_sol: *realized_pnl_sol,
                    pnl_pct: *pnl_pct,
                    holding_period: *holding_period,
                    exit_price: position.current_price,
                    current_sol_balance: self.position_manager.get_available_sol().await,
                    total_realized_pnl_sol: self
                        .position_manager
                        .get_total_realized_pnl_sol()
                        .await,
                    total_closed_positions: self
                        .position_manager
                        .get_total_closed_positions()
                        .await,
                    win_rate_pct: {
                        let total = self.position_manager.get_total_closed_positions().await;
                        let wins = self.position_manager.get_winning_trades().await;
                        if total > 0 {
                            (wins as f64 / total as f64) * 100.0
                        } else {
                            0.0
                        }
                    },
                    avg_pnl_per_trade_sol: {
                        let total = self.position_manager.get_total_closed_positions().await;
                        if total > 0 {
                            self.position_manager.get_total_realized_pnl_sol().await / total as f64
                        } else {
                            0.0
                        }
                    },
                };

                // Notify using the signal notifier in async task
                let notifier = self.signal_notifier.clone();
                tokio::spawn(async move {
                    if let Err(e) = notifier.notify(&notification).await {
                        error!(
                            error = ?e,
                            "Failed to notify position closure",
                        );
                    } else {
                        debug!("Notified position closure");
                    }
                });
                self.update_position_metrics().await;
            }
            PositionEvent::PositionUpdated(position) => {
                debug!(
                    position = ?position,
                    "Handling position update",
                );
                // Check if PnL exceeds take-profit or stop-loss threshold AND we have a non-zero position
                if (position.pnl_pct >= Some(self.pnl_threshold * 100.0)
                    || position.pnl_pct <= Some(-self.stop_loss_threshold * 100.0))
                    && position.amount > 0.0
                {
                    let reason = if position.pnl_pct >= Some(self.pnl_threshold * 100.0) {
                        "take profit"
                    } else {
                        "stop loss"
                    };

                    // Check max sell failures BEFORE attempting to mark
                    if position.sell_failure_count >= self.max_sell_failures {
                        error!(
                            mint = position.mint,
                            position = ?position,
                            failure_count = position.sell_failure_count,
                            limit = self.max_sell_failures,
                            "Skipping PnL-based sell trigger due to max sell failures reached."
                        );
                        return Ok(());
                    }
                    // Check if we can mark this position for selling
                    if !self
                        .position_manager
                        .try_mark_pending_sell(&position.mint)
                        .await
                    {
                        debug!(
                            mint = position.mint,
                            "Sell operation already in progress, skipping concurrent trigger"
                        );
                        return Ok(());
                    }

                    info!(
                        position = ?position,
                        pnl_threshold_pct = self.pnl_threshold * 100.0,
                        stop_loss_threshold_pct = -self.stop_loss_threshold * 100.0,
                        current_pnl_pct = position.pnl_pct,
                        "PnL crossed {} threshold, generating sell order", reason
                    );
                    // Generate sell signal
                    let sell_order = Order {
                        mint: position.mint.clone(),
                        order_type: OrderType::Sell {
                            token_amount: position.amount,
                            clear_position: true, // Sell entire position
                        },
                        price: position.current_price,
                        status: OrderStatus::Pending,
                        timestamp: position.current_price_updated_time,
                        signal_slot: None, // Set signal slot to None for PnL-based sell
                        signal_id: None,   // No signal ID for PnL-based sell
                    };

                    // Execute sell order and handle errors without returning
                    let executor = Arc::clone(&self.order_executor);
                    let event_coordinator = Arc::clone(&self.event_coordinator);
                    let position_manager_clone = Arc::clone(&self.position_manager); // Clone for the async block
                    let mint = sell_order.mint.clone(); // Capture mint before move
                    let sell_order_for_logging = sell_order.clone(); // Clone for logging purposes
                    spawn(async move {
                        // Use imported spawn
                        match executor.execute_market_order(sell_order).await {
                            Ok(execution_event) => {
                                if let Err(e) = event_coordinator
                                    .enqueue_event(SystemEvent::Execution(execution_event))
                                    .await
                                {
                                    error!(
                                        error = ?e,
                                        sell_order = ?sell_order_for_logging,
                                        "Failed to enqueue execution event",
                                    );
                                }
                            }
                            Err(e) => {
                                error!(
                                    error = ?e,
                                    sell_order = ?sell_order_for_logging,
                                    "Failed to execute market order",
                                );
                                // On confirmation failure, clear the pending flag and increment failure count
                                if let Err(clear_err) =
                                    position_manager_clone.clear_pending_sell(&mint).await
                                {
                                    error!(
                                        mint = mint,
                                        sell_order = ?sell_order_for_logging,
                                        error = ?clear_err,
                                        "Failed to clear pending sell flag after PnL sell failure",
                                    );
                                } else {
                                    info!(
                                        mint = mint,
                                        sell_order = ?sell_order_for_logging,
                                        "Cleared pending sell flag after PnL sell failure"
                                    );
                                }
                                if let Err(inc_err) = position_manager_clone
                                    .increment_sell_failure_count(&mint)
                                    .await
                                {
                                    error!(
                                        mint = mint,
                                        sell_order = ?sell_order_for_logging,
                                        error = ?inc_err,
                                        "Failed to increment sell failure count after PnL sell failure",
                                    );
                                } else {
                                    info!(
                                        mint = mint,
                                        sell_order = ?sell_order_for_logging,
                                        "Incremented sell failure count after PnL sell failure"
                                    );
                                }
                            }
                        }
                    });
                }
            }
        }
        self.update_position_metrics().await;
        Ok(())
    }

    pub async fn handle_execution_event(&self, event: &ExecutionEvent) -> Result<()> {
        match event {
            ExecutionEvent::OrderFilled {
                mint,
                token_amount_change,
                quote_amount_change,
                price,
                timestamp,
                slippage,
                clear_position,
                force_position_clear,
                execution_latency_in_slots,
                signal_id: _,
                confirmed_slot: _,
                confirmed_signature: _,
            } => {
                tracing::info!(
                    mint = mint,
                    token_amount_change = token_amount_change,
                    quote_amount_change = quote_amount_change,
                    price = price,
                    timestamp = timestamp.to_rfc3339(),
                    slippage = slippage,
                    clear_position = clear_position,
                    force_position_clear = force_position_clear,
                    "Handling OrderFilled execution event"
                );
                // Update position based on filled order
                match self.position_manager.handle_execution(event).await {
                    Ok(position_event) => {
                        // Enqueue position update event
                        if let Err(e) = self
                            .event_coordinator
                            .enqueue_event(SystemEvent::Position(position_event))
                            .await
                        {
                            error!("Failed to enqueue position event: {:?}", e);
                        }
                    }
                    Err(e) => {
                        error!("Error handling execution in position manager: {:?}", e);
                    }
                }

                // Track slot latency if metrics are enabled
                if let Some(slots) = execution_latency_in_slots {
                    info!(
                        mint = mint,
                        clear_position = clear_position,
                        latency_in_slots = slots,
                        "Calculated execution latency in position handler (signal slot -> filled slot)",
                    );

                    if let Some(metrics) = &self.metrics {
                        metrics.signal_execution_slot_latency.observe(*slots as f64);
                    }
                }
            }
            ExecutionEvent::OrderRejected { mint, reason } => {
                error!("Order rejected for {}: {}", mint, reason);
            }
        }
        Ok(())
    }

    pub async fn handle_timer_event(&self, timer_event: &TimerEvent) -> Result<()> {
        // Get orders from position manager
        let orders = self.position_manager.handle_timer(timer_event).await?;

        // Execute returned orders
        for order in orders {
            let mint = order.mint.clone();

            if matches!(order.order_type, OrderType::Sell { .. }) {
                // Check max sell failures BEFORE attempting to mark
                if let Some(pos) = self.position_manager.get_position(&mint).await {
                    if pos.sell_failure_count >= self.max_sell_failures {
                        warn!(
                            mint = mint,
                            count = pos.sell_failure_count,
                            limit = self.max_sell_failures,
                            "Max sell failures reached for timer-based sell, skipping"
                        );
                        continue; // Skip this order
                    }
                } else {
                    error!(
                        mint = mint,
                        "Could not find position to check failure count for timer sell"
                    );
                    continue; // Skip if position somehow doesn't exist
                }

                // Check if we can mark this position for selling
                if !self.position_manager.try_mark_pending_sell(&mint).await {
                    debug!(
                        mint,
                        "Sell operation already in progress, skipping concurrent trigger",
                    );
                    continue;
                }
            }

            let executor = Arc::clone(&self.order_executor);
            let event_coordinator = Arc::clone(&self.event_coordinator);
            // Clone position manager and mint for the async block
            let position_manager_clone = Arc::clone(&self.position_manager);
            let mint_clone = mint.clone(); // Clone mint as well
            let order_for_logging = order.clone(); // Clone order for logging in error case

            spawn(async move {
                // Use imported spawn
                match executor.execute_market_order(order).await {
                    Ok(execution_event) => {
                        if let Err(e) = event_coordinator
                            .enqueue_event(SystemEvent::Execution(execution_event))
                            .await
                        {
                            error!(
                                err = ?e,
                                order = ?order_for_logging,
                                "Failed to enqueue execution event",
                            );
                        }
                    }
                    Err(e) => {
                        // 1. Log the error (existing behavior, keep format)
                        error!(
                            err = ?e, // Keep original variable name 'err'
                            order = ?order_for_logging, // Log the cloned order
                            "Failed to execute market order",
                        );

                        // 2. Clear the pending sell flag
                        if let Err(clear_err) =
                            position_manager_clone.clear_pending_sell(&mint_clone).await
                        {
                            error!(
                                mint = mint_clone,
                                error = ?clear_err,
                                "Failed to clear pending sell flag after timer sell failure",
                            );
                        } else {
                            info!(
                                mint = mint_clone,
                                "Cleared pending sell flag after timer sell failure"
                            );
                        }

                        // 3. Increment the sell failure count
                        if let Err(inc_err) = position_manager_clone
                            .increment_sell_failure_count(&mint_clone)
                            .await
                        {
                            error!(
                                mint = mint_clone,
                                error = ?inc_err,
                                "Failed to increment sell failure count after timer sell failure",
                            );
                        } else {
                            info!(
                                mint = mint_clone,
                                "Incremented sell failure count after timer sell failure"
                            );
                        }
                    }
                }
            });
        }
        Ok(())
    }

    pub async fn update_price(
        &self,
        mint: &str,
        price: f64,
        timestamp: DateTime<Utc>,
    ) -> Result<()> {
        if let Ok(position_event) = self
            .position_manager
            .update_price(mint, price, timestamp)
            .await
        {
            self.event_coordinator
                .enqueue_event(SystemEvent::Position(position_event))
                .await?;
        }
        Ok(())
    }

    pub async fn update_position_metrics(&self) {
        if let Some(metrics) = &self.metrics {
            // Get current open positions count
            let open_positions = self.position_manager.get_open_position_count().await as f64;
            metrics.open_positions.set(open_positions);

            // Get available SOL
            metrics
                .available_sol
                .set(self.position_manager.get_available_sol().await);

            // Get realized PnL
            metrics
                .realized_pnl
                .set(self.position_manager.get_total_realized_pnl_sol().await);
        }
    }

    pub async fn handle_signal(&self, signal: &dyn TradableSignal) -> Result<()> {
        // First, let the order executor cache the signal
        if let Err(e) = self.order_executor.handle_signal(signal).await {
            tracing::error!(err = ?e, "Failed to cache signal in order executor");
        }

        // Get the mint from the signal
        let mint = match signal.get_mint() {
            Some(mint) => mint,
            None => {
                debug!("Signal does not have a valid mint, skipping");
                return Ok(());
            }
        };

        // Check if we've already bought this mint before
        if !self.position_manager.try_mark_for_buying(mint).await {
            tracing::info!(
                mint,
                signal_id = signal.signal_id(),
                "Mint has already been bought before, skipping signal",
            );
            return Ok(());
        }

        // Generate order from position manager
        match self.position_manager.handle_signal(signal).await {
            Ok(Some(order)) => {
                info!(
                    mint = order.mint,
                    signal_id = signal.signal_id(),
                    order_type = ?order.order_type,
                    price = order.price,
                    "Generated order",
                );
                // Execute the order
                let executor = Arc::clone(&self.order_executor);
                let event_coordinator = Arc::clone(&self.event_coordinator);
                tokio::spawn(async move {
                    match executor.execute_market_order(order).await {
                        Ok(execution_event) => {
                            if let Err(e) = event_coordinator
                                .enqueue_event(SystemEvent::Execution(execution_event))
                                .await
                            {
                                error!("Failed to enqueue execution event: {:?}", e);
                            }
                        }
                        Err(e) => {
                            error!("Failed to execute market order: {:?}", e);
                        }
                    }
                });
                Ok(())
            }
            Ok(None) => {
                debug!("Position manager returned no order for signal");
                Ok(())
            }
            Err(e) => {
                match e {
                    PositionError::InsufficientSolBalance { .. } => {
                        debug!(
                            "Insufficient SOL balance, skipping order generation: {:?}",
                            e
                        );
                        Ok(()) // Treat as informational, not a failure
                    }
                    PositionError::MaxOpenPositionsReached(limit) => {
                        debug!(
                            "Maximum open positions limit ({}) reached, skipping order generation",
                            limit
                        );
                        Ok(()) // Treat as informational, not a failure
                    }
                    _ => {
                        // Treat other errors as more significant
                        error!("Error generating order from signal: {:?}", e);
                        Err(e.into()) // Propagate other errors
                    }
                }
            }
        }
    }
}
