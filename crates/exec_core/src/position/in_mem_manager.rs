use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use prometheus::Registry;
use solana_sdk::signature::Signature;
use tracing::{debug, error, info};

use crate::{
    domain::TimerEvent,
    execution::{ExecutionEvent, Order, OrderStatus, OrderType},
    position::{
        errors::PositionError, metrics::PositionManagerMetrics, Position, PositionEvent,
        PositionManager,
    },
    signal::TradableSignal,
};

const POSITION_DUST_THRESHOLD: f64 = 1e-6;

struct InMemoryPositionManagerState {
    positions: HashMap<String, Position>,
    available_sol: f64,
    pending_sells: HashSet<String>,
    bought_mints: HashSet<String>, // Tracks mints we've ever bought
    total_realized_pnl_sol: f64,
    total_closed_positions: u32,
    winning_trades: u32,
}

pub struct InMemoryPositionManager {
    state: Mutex<InMemoryPositionManagerState>,
    trade_amount_sol: f64,
    max_holding_period: chrono::Duration,
    metrics: Arc<PositionManagerMetrics>,
    max_open_positions: u32, // Maximum number of positions that can be open simultaneously
}

impl InMemoryPositionManager {
    // Getter for max_holding_period
    pub fn get_max_holding_period(&self) -> chrono::Duration {
        self.max_holding_period
    }

    // Getter for pending_sells
    pub fn get_pending_sells(&self) -> HashSet<String> {
        self.state.lock().unwrap().pending_sells.clone()
    }

    // Check if a mint is in pending_sells
    pub fn is_pending_sell(&self, mint: &str) -> bool {
        self.state.lock().unwrap().pending_sells.contains(mint)
    }

    pub fn new(
        trade_amount_sol: f64,
        initial_sol: f64,
        max_holding_period: chrono::Duration,
        max_open_positions: u32,
        registry: &Registry,
    ) -> Self {
        tracing::info!(
            trade_amount_sol,
            initial_sol,
            max_holding_period_secs = max_holding_period.num_seconds(),
            max_open_positions,
            "Creating InMemoryPositionManager"
        );
        let state = InMemoryPositionManagerState {
            positions: HashMap::new(),
            available_sol: initial_sol,
            pending_sells: HashSet::new(),
            bought_mints: HashSet::new(),
            total_realized_pnl_sol: 0.0,
            total_closed_positions: 0,
            winning_trades: 0,
        };

        let metrics = Arc::new(
            PositionManagerMetrics::new(registry)
                .expect("Failed to create position manager metrics"),
        );

        Self {
            state: Mutex::new(state),
            trade_amount_sol,
            max_holding_period,
            metrics,
            max_open_positions,
        }
    }
}

#[async_trait]
impl PositionManager for InMemoryPositionManager {
    async fn get_available_sol(&self) -> f64 {
        self.state.lock().unwrap().available_sol
    }

    async fn get_total_realized_pnl_sol(&self) -> f64 {
        self.state.lock().unwrap().total_realized_pnl_sol
    }

    async fn get_total_closed_positions(&self) -> u32 {
        self.state.lock().unwrap().total_closed_positions
    }

    async fn get_winning_trades(&self) -> u32 {
        self.state.lock().unwrap().winning_trades
    }

    async fn get_open_position_count(&self) -> u32 {
        self.state.lock().unwrap().positions.len() as u32
    }

    async fn try_mark_for_buying(&self, mint: &str) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.bought_mints.contains(mint) {
            false // Already bought this mint
        } else {
            state.bought_mints.insert(mint.to_string());
            true // Successfully marked for buying
        }
    }

    async fn remove_position(&self, mint: &str) -> Result<Option<Position>, PositionError> {
        let mut state = self.state.lock().unwrap();
        Ok(state.positions.remove(mint))
    }

    async fn get_all_open_positions(&self) -> Vec<Position> {
        let state = self.state.lock().unwrap();
        state.positions.values().cloned().collect()
    }

    async fn handle_execution(
        &self,
        event: &ExecutionEvent,
    ) -> Result<PositionEvent, PositionError> {
        info!(?event, "Handling execution event");

        match event {
            ExecutionEvent::OrderFilled {
                mint,
                token_amount_change,
                quote_amount_change,
                price,
                timestamp,
                slippage: _,
                clear_position,
                force_position_clear,
                execution_latency_in_slots: _,
                confirmed_slot,
                confirmed_signature,
                signal_id,
            } => {
                if *force_position_clear {
                    tracing::info!(
                        mint = mint,
                        "Force position clear flag set, clearing position without metrics calculation"
                    );

                    let mut state = self.state.lock().unwrap();
                    // Remove the position if it exists
                    if let Some(position) = state.positions.remove(mint) {
                        // Clear pending sell flag
                        state.pending_sells.remove(mint);

                        // Return position closed event without calculating metrics
                        return Ok(PositionEvent::PositionClosed {
                            position: position.clone(),
                            realized_pnl_sol: None, // No PnL calculation when force clearing
                            pnl_pct: None,          // No PnL calculation when force clearing
                            holding_period: timestamp.signed_duration_since(position.entry_time),
                            signal_id: position.signal_id.clone(),
                        });
                    } else {
                        debug!(mint = mint, "Position already cleared or doesn't exist");
                        return Err(PositionError::PositionNotFound(mint.to_string()));
                    }
                }

                // Continue with existing logic for normal order fills
                self.handle_order_filled(
                    mint,
                    *token_amount_change,
                    quote_amount_change,
                    *price,
                    *timestamp,
                    *clear_position,
                    signal_id.clone(),
                    *confirmed_slot,
                    *confirmed_signature,
                )
            }
            ExecutionEvent::OrderRejected { mint, reason } => {
                info!("Order rejected for mint={}, reason={}", mint, reason);
                self.metrics
                    .order_rejected_handled
                    .with_label_values(&["reason"])
                    .inc();
                // Clear pending sell flag if order was rejected
                self.state.lock().unwrap().pending_sells.remove(mint);
                Err(PositionError::OrderRejected(format!(
                    "Order rejected for {}: {}",
                    mint, reason
                )))
            }
        }
    }

    async fn get_position(&self, mint: &str) -> Option<Position> {
        self.state.lock().unwrap().positions.get(mint).cloned()
    }

    async fn update_price(
        &self,
        mint: &str,
        price: f64,
        timestamp: DateTime<Utc>,
    ) -> Result<PositionEvent, PositionError> {
        self.metrics.update_price_calls.with_label_values(&[]).inc();
        let mut state = self.state.lock().unwrap();
        if let Some(position) = state.positions.get_mut(mint) {
            position.current_price = Some(price);
            position.current_price_updated_time = timestamp;
            position.pnl_pct = calculate_pnl_pct(position);
            Ok(PositionEvent::PositionUpdated(position.clone()))
        } else {
            Err(PositionError::PositionNotFound(mint.to_string()))
        }
    }

    async fn handle_signal(
        &self,
        signal: &dyn TradableSignal,
    ) -> Result<Option<Order>, PositionError> {
        // Skip signals that aren't tradable (have empty mint)
        let mint = match signal.get_mint() {
            Some(mint) if !mint.is_empty() => mint,
            _ => {
                tracing::info!("Skipping signal without mint",);
                return Ok(None);
            }
        };

        // Lock state to check limits
        let state = self.state.lock().unwrap();

        // Check max open positions limit
        let current_open_positions = state.positions.len() as u32;
        if current_open_positions >= self.max_open_positions {
            tracing::info!(
                mint = mint,
                current_open_positions,
                max_open_positions = self.max_open_positions,
                "Skipping signal: Maximum open positions limit reached"
            );
            // No need to keep state locked, drop it before returning
            drop(state);
            return Err(PositionError::MaxOpenPositionsReached(
                self.max_open_positions,
            ));
        }

        // Check if we have enough SOL for the trade (using locked state)
        let available_sol = state.available_sol;
        // Unlock state as it's no longer needed for the rest of the signal processing
        drop(state);
        if available_sol < self.trade_amount_sol {
            tracing::info!(
                mint = mint,
                available_sol,
                trade_amount_sol = self.trade_amount_sol,
                "Insufficient SOL",
            );
            return Err(PositionError::InsufficientSolBalance {
                available: available_sol,
                required: self.trade_amount_sol,
            });
        }

        // Calculate token amount based on fixed SOL trade size
        let price = match signal.get_price() {
            Some(price) => price,
            None => {
                tracing::info!(mint = mint, "Skipping signal without price",);
                return Ok(None);
            }
        };

        let timestamp = match signal.get_timestamp() {
            Some(ts) => ts,
            None => {
                tracing::info!(mint = mint, "Skipping signal without timestamp",);
                return Ok(None);
            }
        };

        let token_amount = self.trade_amount_sol / price;
        info!(
            mint = mint,
            token_amount,
            price,
            sol_amount = self.trade_amount_sol,
            "Creating buy order",
        );

        // Create buy order
        let order = Order {
            mint: mint.to_string(),
            order_type: OrderType::Buy {
                sol_amount: self.trade_amount_sol,
            },
            price: Some(price),
            status: OrderStatus::Pending,
            timestamp,
            signal_slot: signal.get_slot(), // Set from signal
            signal_id: Some(signal.signal_id().to_string()),
        };

        Ok(Some(order))
    }

    #[tracing::instrument(skip(self, event), level = "trace")]
    async fn handle_timer(&self, event: &TimerEvent) -> Result<Vec<Order>, PositionError> {
        self.metrics
            .timer_events_handled
            .with_label_values(&[])
            .inc();
        let mut orders = Vec::new();

        // First, collect the mints that need sell orders
        let positions_to_sell = {
            let state = self.state.lock().unwrap();
            state
                .positions
                .iter()
                .filter(|(mint, position)| {
                    // Skip if we already have a pending sell for this position
                    if state.pending_sells.contains(*mint) {
                        debug!("Skipping position {} - pending sell already exists", mint);
                        return false;
                    }

                    // Check if position has exceeded max holding period
                    let position_age = event.timestamp.signed_duration_since(position.entry_time);

                    // Check if position has exceeded max holding period
                    if position_age >= self.max_holding_period {
                        tracing::info!(
                            mint = mint,
                            position_age = ?position_age,
                            max_holding_period = ?self.max_holding_period,
                            "Position exceeded max holding period"
                        );
                        true
                    } else {
                        false
                    }
                })
                .map(|(mint, position)| (mint.clone(), position.clone()))
                .collect::<Vec<_>>()
        };

        // Now create orders
        for (mint, position) in positions_to_sell {
            info!(
                mint,
                "Position exceeded max holding period - creating sell order",
            );

            // Create market sell order for entire position
            let order = Order {
                mint: mint.clone(),
                order_type: OrderType::Sell {
                    token_amount: position.amount,
                    clear_position: true,
                },
                price: position.current_price,
                status: OrderStatus::Pending,
                timestamp: event.timestamp,
                signal_slot: None, // No signal slot for timer events
                signal_id: None,   // No signal ID for timer events
            };

            orders.push(order);
        }

        Ok(orders)
    }

    // New atomic method that checks and updates pending_sells status
    async fn try_mark_pending_sell(&self, mint: &str) -> bool {
        let mut state = self.state.lock().unwrap();
        if state.pending_sells.contains(mint) {
            false // Already pending, can't add
        } else {
            state.pending_sells.insert(mint.to_string());
            true // Successfully marked as pending
        }
    }

    async fn clear_pending_sell(&self, mint: &str) -> Result<(), PositionError> {
        let mut state = self.state.lock().unwrap();
        if state.pending_sells.remove(mint) {
            info!(mint, "Cleared pending sell flag");
            Ok(())
        } else {
            // This might happen if it was already cleared or never existed
            info!(
                mint,
                "Attempted to clear pending sell flag, but it was not set"
            );
            Ok(()) // Not an error state, just means it wasn't pending
        }
    }

    async fn increment_sell_failure_count(&self, mint: &str) -> Result<(), PositionError> {
        let mut state = self.state.lock().unwrap();
        if let Some(position) = state.positions.get_mut(mint) {
            position.sell_failure_count += 1;
            info!(
                mint,
                new_count = position.sell_failure_count,
                "Incremented sell failure count"
            );
            Ok(())
        } else {
            error!(
                mint,
                "Attempted to increment sell failure count for non-existent position"
            );
            Err(PositionError::PositionNotFound(mint.to_string()))
        }
    }

    async fn add_orphan_position(&self, mint: String, amount: u64) -> Result<(), PositionError> {
        let timestamp = chrono::Utc::now();
        let position = Position {
            mint: mint.clone(),
            amount: amount as f64, // Convert from u64 to f64
            entry_price: None,     // Unknown entry price
            current_price: None,   // Unknown current price
            current_price_updated_time: timestamp,
            pnl_pct: None,                                                // Unknown PnL
            entry_time: timestamp, // Use current time as entry time
            entry_slot: 0,         // Unknown entry slot
            entry_signature: solana_sdk::signature::Signature::default(), // Default signature
            signal_id: None,       // No signal ID for orphan positions
            sell_failure_count: 0, // Initialize failure count
        };

        info!(
            mint = mint,
            amount = amount,
            "Adding orphan position to manager"
        );

        let mut state = self.state.lock().unwrap();
        // Mark mint as bought to prevent repeat buys
        state.bought_mints.insert(mint.clone());
        // Add position to managed positions
        state.positions.insert(mint, position);

        // Update metrics
        self.metrics
            .orphan_positions_added
            .with_label_values(&[])
            .inc();

        Ok(())
    }
}

impl InMemoryPositionManager {
    fn handle_order_filled(
        &self,
        mint: &str,
        token_amount_change: f64,
        quote_amount_change: &Option<f64>,
        price: Option<f64>,
        timestamp: DateTime<Utc>,
        clear_position: bool,
        signal_id: Option<String>,
        confirmed_slot: Option<u64>,
        confirmed_signature: Option<Signature>,
    ) -> Result<PositionEvent, PositionError> {
        let mut state = self.state.lock().unwrap();
        debug!(
            mint = mint,
            token_amount_change = token_amount_change,
            quote_amount_change = ?quote_amount_change,
            price = price,
            timestamp = %timestamp,
            signal_id = ?signal_id,
            "Updating position based on OrderFilled event"
        );
        debug!(
            "Pre-execution state - available_sol={}, positions={:?}",
            state.available_sol, state.positions
        );

        // Update SOL balance
        self.update_sol_balance(&mut state, token_amount_change, quote_amount_change, price);

        // Track buys in bought_mints set
        if token_amount_change > 0.0 {
            state.bought_mints.insert(mint.to_string());
        }

        // Get or create position and track if it was newly created
        let (mut position, was_new_position) = self.get_or_create_position(
            &mut state,
            mint,
            price,
            timestamp,
            signal_id,
            confirmed_slot,
            confirmed_signature,
        );

        // Update position based on trade type
        if token_amount_change > 0.0 {
            self.update_position_for_buy(&mut position, token_amount_change, price);
        } else {
            self.update_position_for_sell(&mut position, token_amount_change, clear_position);
        }

        // Update price and PnL
        position.current_price = price;
        position.pnl_pct = calculate_pnl_pct(&position);

        // Check if we should remove the position
        let should_remove = position.amount.abs() < POSITION_DUST_THRESHOLD;
        let result = if should_remove {
            let realized_pnl =
                self.calculate_realized_pnl(&position, token_amount_change, quote_amount_change);
            self.update_trade_statistics(&mut state, &position, realized_pnl, timestamp);

            state.pending_sells.remove(mint);

            PositionEvent::PositionClosed {
                position: position.clone(),
                realized_pnl_sol: realized_pnl,
                pnl_pct: position.pnl_pct,
                holding_period: timestamp.signed_duration_since(position.entry_time),
                signal_id: position.signal_id.clone(),
            }
        } else if was_new_position {
            PositionEvent::PositionCreated(position.clone())
        } else {
            PositionEvent::PositionUpdated(position.clone())
        };

        // Update or remove the position
        if should_remove {
            state.positions.remove(mint);
        } else {
            state.positions.insert(mint.to_string(), position);
        }

        info!(?result, "Position updated");
        debug!(
            "Post-execution state - available_sol={}, positions={:?}",
            state.available_sol, state.positions
        );

        Ok(result)
    }

    fn update_sol_balance(
        &self,
        state: &mut InMemoryPositionManagerState,
        token_amount_change: f64,
        quote_amount_change: &Option<f64>,
        price: Option<f64>,
    ) {
        // Calculate SOL change
        let sol_change = match quote_amount_change {
            Some(amount) => amount.abs(),
            None => {
                if price.is_none() {
                    tracing::error!(
                        "Cannot calculate SOL change - both quote_amount_change and price are None"
                    );
                    0.0
                } else {
                    token_amount_change.abs() * price.unwrap()
                }
            }
        };

        tracing::info!(
            sol_change,
            available_sol = state.available_sol,
            "Updated available SOL after trade"
        );

        // Update balance based on trade direction
        if token_amount_change > 0.0 {
            // Buy - subtract from available SOL
            state.available_sol -= sol_change.abs();
        } else {
            // Sell - add to available SOL
            state.available_sol += sol_change.abs();
        }
    }

    fn get_or_create_position(
        &self,
        state: &InMemoryPositionManagerState,
        mint: &str,
        price: Option<f64>,
        timestamp: DateTime<Utc>,
        signal_id: Option<String>,
        confirmed_slot: Option<u64>,
        confirmed_signature: Option<Signature>,
    ) -> (Position, bool) {
        if let Some(pos) = state.positions.get(mint) {
            (pos.clone(), false)
        } else {
            (
                Position {
                    mint: mint.to_string(),
                    amount: 0.0,
                    entry_price: Some(0.0),
                    current_price: price,
                    current_price_updated_time: timestamp,
                    pnl_pct: Some(0.0),
                    entry_time: timestamp,
                    entry_slot: confirmed_slot.unwrap_or(0), // Default to 0 if None
                    entry_signature: confirmed_signature.unwrap_or_default(), // Default signature if None
                    signal_id,             // Use passed signal_id for new positions
                    sell_failure_count: 0, // Initialize failure count
                },
                true,
            )
        }
    }

    fn update_position_for_buy(
        &self,
        position: &mut Position,
        token_amount_change: f64,
        price: Option<f64>,
    ) {
        let (price, entry_price) = match (price, position.entry_price) {
            (Some(p), Some(ep)) => (p, ep),
            _ => {
                error!(
                    "Cannot update position for buy - price or entry_price is None for mint {}",
                    position.mint
                );
                return;
            }
        };

        // Calculate total value using the ORIGINAL position amount
        let original_amount = position.amount;
        let total_value = original_amount * entry_price + token_amount_change * price;

        // Now update the position amount
        position.amount += token_amount_change;

        // Calculate new average price
        position.entry_price = Some(total_value / position.amount);
    }

    fn update_position_for_sell(
        &self,
        position: &mut Position,
        token_amount_change: f64,
        clear_position: bool,
    ) {
        // For sells, keep original entry price and adjust amount
        if clear_position {
            // If clear_position is true, set amount to zero to avoid rounding errors
            position.amount = 0.0;
        } else {
            // Otherwise just reduce the amount as normal
            position.amount += token_amount_change;
        }
    }

    fn calculate_realized_pnl(
        &self,
        position: &Position,
        token_amount_change: f64,
        quote_amount_change: &Option<f64>,
    ) -> Option<f64> {
        match quote_amount_change {
            Some(quote_change) => Some(*quote_change),
            None => match (position.current_price, position.entry_price) {
                (Some(current), Some(entry)) => Some((current - entry) * token_amount_change.abs()),
                _ => None,
            },
        }
    }

    fn update_trade_statistics(
        &self,
        state: &mut InMemoryPositionManagerState,
        position: &Position,
        realized_pnl: Option<f64>,
        timestamp: DateTime<Utc>,
    ) {
        if let Some(pnl) = realized_pnl {
            state.total_realized_pnl_sol += pnl;
        }
        state.total_closed_positions += 1;

        if position.pnl_pct > Some(0.0) {
            state.winning_trades += 1;
        }

        info!(
            mint = position.mint,
            entry_price = position.entry_price,
            exit_price = position.current_price,
            realized_pnl_sol = ?realized_pnl,
            pnl_pct = position.pnl_pct,
            holding_period = %timestamp.signed_duration_since(position.entry_time),
            "Trade closed"
        );

        info!(
            mint = position.mint,
            total_realized_pnl_sol = state.total_realized_pnl_sol,
            total_trades = state.total_closed_positions,
            winning_trades = state.winning_trades,
            win_rate_pct =
                (state.winning_trades as f64 / state.total_closed_positions as f64) * 100.0,
            avg_pnl_per_trade_sol =
                state.total_realized_pnl_sol / state.total_closed_positions as f64,
            "Strategy performance update"
        );
    }
}

fn calculate_pnl_pct(position: &Position) -> Option<f64> {
    match (position.current_price, position.entry_price) {
        (Some(current), Some(entry)) if entry != 0.0 => Some(((current - entry) / entry) * 100.0),
        _ => None,
    }
}
