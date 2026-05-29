use chrono::{DateTime, Utc};
use solana_sdk::signature::Signature;

#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub mint: String,
    pub amount: f64,
    pub entry_price: Option<f64>,
    pub current_price: Option<f64>,
    pub current_price_updated_time: DateTime<Utc>,
    pub pnl_pct: Option<f64>,       // Percentage PnL
    pub entry_time: DateTime<Utc>,  // Time when the position was initiated (first buy)
    pub entry_slot: u64,            // Slot when the first buy transaction was confirmed
    pub entry_signature: Signature, // Signature of the first buy
    pub signal_id: Option<String>,  // ID of the signal that triggered this position
    pub sell_failure_count: u32,    // Track consecutive sell confirmation failures
}

#[derive(Debug, Clone, PartialEq)]
pub enum PositionEvent {
    PositionCreated(Position),
    PositionUpdated(Position),
    PositionClosed {
        position: Position,
        realized_pnl_sol: Option<f64>,
        pnl_pct: Option<f64>,
        holding_period: chrono::Duration,
        signal_id: Option<String>, // ID of the signal that initially opened the position
    },
}
