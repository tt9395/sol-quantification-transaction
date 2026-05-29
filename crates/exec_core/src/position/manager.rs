use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::{
    domain::TimerEvent,
    execution::{ExecutionEvent, Order},
    position::{errors::PositionError, Position, PositionEvent},
    signal::TradableSignal,
};

#[async_trait]
pub trait PositionManager: Send + Sync {
    async fn handle_execution(
        &self,
        event: &ExecutionEvent,
    ) -> Result<PositionEvent, PositionError>;
    async fn get_position(&self, mint: &str) -> Option<Position>;
    async fn update_price(
        &self,
        mint: &str,
        price: f64,
        timestamp: DateTime<Utc>,
    ) -> Result<PositionEvent, PositionError>;

    /// Handle a signal and potentially generate an order for execution
    /// Returns Ok(Some(Order)) if an order should be executed, Ok(None) if no action is needed
    async fn handle_signal(
        &self,
        signal: &dyn TradableSignal,
    ) -> Result<Option<Order>, PositionError>;

    /// Handle timer events for periodic position maintenance
    /// Returns Ok(()) if successful, Err(PositionError) if any issues occur
    async fn handle_timer(&self, event: &TimerEvent) -> Result<Vec<Order>, PositionError>;

    /// Get current available SOL balance
    async fn get_available_sol(&self) -> f64;

    /// Get total realized PnL in SOL
    async fn get_total_realized_pnl_sol(&self) -> f64;

    /// Get total number of closed positions
    async fn get_total_closed_positions(&self) -> u32;

    /// Get number of winning trades
    async fn get_winning_trades(&self) -> u32;

    /// Get the number of currently open positions
    async fn get_open_position_count(&self) -> u32;

    /// Try mark a mint in pending sell state
    async fn try_mark_pending_sell(&self, mint: &str) -> bool;

    /// Try to mark a mint for buying.
    async fn try_mark_for_buying(&self, mint: &str) -> bool;

    /// Remove a position from the manager, typically used when an on-chain check reveals
    /// the position doesn't actually exist despite the manager thinking it does.
    /// Returns the removed position if it existed.
    async fn remove_position(&self, mint: &str) -> Result<Option<Position>, PositionError>;

    /// Get a list of all currently open positions according to the manager.
    async fn get_all_open_positions(&self) -> Vec<Position>;

    /// Clears the pending sell flag for a given mint. Should be called after a sell confirmation failure.
    async fn clear_pending_sell(&self, mint: &str) -> Result<(), PositionError>;

    /// Increments the sell failure counter for a given mint.
    async fn increment_sell_failure_count(&self, mint: &str) -> Result<(), PositionError>;

    /// Add an orphan position to the manager
    /// This is used when the position exists on-chain but is not tracked by the manager
    async fn add_orphan_position(&self, mint: String, amount: u64) -> Result<(), PositionError>;
}
