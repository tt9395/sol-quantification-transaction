use std::{collections::HashMap, sync::Arc};

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use solana_sdk::signature::Signature;
use tokio::sync::Mutex;
use tracing::instrument;
use trading_types::TokenTradeEvent;

use super::OrderExecutor;
use crate::execution::order::{ExecutionEvent, Order, OrderType};

/// Backtest-specific executor that:
/// - Tracks last trade prices
/// - Applies configurable slippage
/// - Simulates market fills
#[derive(Clone)]
pub struct BacktestOrderExecutor {
    last_prices: Arc<Mutex<HashMap<String, f64>>>, // Last trade price by mint
    buy_slippage: f64,                             // Slippage percentage (e.g. 0.01 for 1%)
    sell_slippage: f64,                            // Slippage percentage (e.g. 0.01 for 1%)
}

impl BacktestOrderExecutor {
    /// Get the last price for a given token
    pub async fn last_prices(&self, mint: &str) -> Option<f64> {
        let prices = self.last_prices.lock().await;
        prices.get(mint).copied()
    }
}

impl BacktestOrderExecutor {
    pub fn new(buy_slippage: f64, sell_splippage: f64) -> Self {
        Self {
            last_prices: Arc::new(Mutex::new(HashMap::new())),
            buy_slippage: buy_slippage,
            sell_slippage: sell_splippage,
        }
    }
}

#[async_trait]
impl OrderExecutor for BacktestOrderExecutor {
    #[instrument(skip(self))]
    async fn execute_market_order(&self, order: Order) -> Result<ExecutionEvent> {
        let price = {
            let prices = self.last_prices.lock().await;
            prices
                .get(&order.mint)
                .ok_or_else(|| anyhow!("No price data for {}", order.mint))?
                .clone()
        };

        // Apply slippage based on order direction
        let (amount, executed_price, clear_position, slippage) = match &order.order_type {
            OrderType::Buy { sol_amount } => (
                *sol_amount,
                price * (1.0 + self.buy_slippage), // Buy slippage
                false,
                self.buy_slippage,
            ),
            OrderType::Sell {
                token_amount,
                clear_position,
            } => (
                -*token_amount,                     // Negative amount for sell
                price * (1.0 - self.sell_slippage), // Sell slippage
                *clear_position,
                self.sell_slippage,
            ),
        };

        Ok(ExecutionEvent::OrderFilled {
            mint: order.mint,
            token_amount_change: amount,
            quote_amount_change: None,
            price: Some(executed_price),
            timestamp: order.timestamp,
            slippage: Some(slippage),
            clear_position: clear_position,
            force_position_clear: false,
            execution_latency_in_slots: None,
            signal_id: None,
            confirmed_slot: Some(0), // Placeholder for backtest
            confirmed_signature: Some(Signature::default()), // Placeholder for backtest
        })
    }

    #[instrument(skip(self))]
    async fn handle_token_trade(&self, trade: &TokenTradeEvent) -> Result<()> {
        if let Some(price) = trade.spot_price() {
            let mut prices = self.last_prices.lock().await;
            prices.insert(trade.base_token_mint().to_string(), price);
        }
        Ok(())
    }
}
