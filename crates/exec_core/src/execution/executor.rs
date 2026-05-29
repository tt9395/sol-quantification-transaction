use anyhow::Result;
use async_trait::async_trait;
use trading_types::TokenTradeEvent;

use crate::{
    execution::order::{ExecutionEvent, Order},
    signal::TradableSignal,
};

#[async_trait]
pub trait OrderExecutor: Send + Sync + 'static {
    /// Execute a market order and return execution event
    async fn execute_market_order(&self, order: Order) -> Result<ExecutionEvent>;

    /// Update internal state from trade events.
    /// Can be used to confirm trades.
    async fn handle_token_trade(&self, trade: &TokenTradeEvent) -> Result<()>;

    /// Handle signal data for potential optimization
    async fn handle_signal(&self, _signal: &dyn TradableSignal) -> Result<()> {
        // Default implementation does nothing
        Ok(())
    }
}

pub struct NoopOrderExecutor;

#[async_trait]
impl OrderExecutor for NoopOrderExecutor {
    async fn execute_market_order(&self, order: Order) -> Result<ExecutionEvent> {
        Ok(ExecutionEvent::OrderRejected {
            mint: order.mint,
            reason: "No-op executor".to_string(),
        })
    }

    async fn handle_token_trade(&self, _trade: &TokenTradeEvent) -> Result<()> {
        Ok(())
    }
}
