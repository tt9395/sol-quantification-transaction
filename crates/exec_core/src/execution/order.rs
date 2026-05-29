use chrono::{DateTime, Utc};
use solana_sdk::signature::Signature;

#[derive(Debug, Clone, PartialEq)]
pub enum OrderType {
    Buy {
        // sol amount in SOL, not in lamports.
        sol_amount: f64,
    },
    Sell {
        // token amount in standard unit, not in base units.
        token_amount: f64,
        clear_position: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub mint: String,
    pub order_type: OrderType,
    pub price: Option<f64>,
    pub status: OrderStatus,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub signal_slot: Option<u64>,
    pub signal_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrderStatus {
    Pending,
    Filled(DateTime<Utc>),
    Rejected(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SimulationMode {
    Pure,     // Current simulation that just returns fake values
    RpcBased, // New simulation that uses RPC endpoint simulation
    Disabled, // No simulation (real execution)
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExecutionEvent {
    OrderFilled {
        mint: String,
        // token_amount_change is in standard unit, not base unit.
        token_amount_change: f64,
        quote_amount_change: Option<f64>,
        price: Option<f64>,
        timestamp: DateTime<Utc>,
        slippage: Option<f64>,
        clear_position: bool,
        force_position_clear: bool,
        execution_latency_in_slots: Option<u64>,
        confirmed_slot: Option<u64>, // Slot when the transaction was confirmed (None if not confirmed)
        confirmed_signature: Option<Signature>, // Signature of the confirmed transaction (None if not confirmed)
        signal_id: Option<String>, // ID of the signal that triggered the original order
    },
    OrderRejected {
        mint: String,
        reason: String,
    },
}
