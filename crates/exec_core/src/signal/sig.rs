use std::{any::Any, fmt::Debug};

use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::notifier::Notifiable;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SignalMetadata {
    id: String,
    timestamp: DateTime<Utc>,
}

impl SignalMetadata {
    pub fn new() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }
}

pub trait TradableSignal: Send + Sync + Debug {
    fn signal_id(&self) -> &str;
    fn signal_type(&self) -> &str;
    fn get_mint(&self) -> Option<&str>;
    fn get_price(&self) -> Option<f64>;
    fn get_timestamp(&self) -> Option<DateTime<Utc>>;
    fn get_slot(&self) -> Option<u64>;
    fn get_creator(&self) -> Option<solana_sdk::pubkey::Pubkey>;
    fn as_notifiable(&self) -> Option<Box<dyn Notifiable + Send + Sync>>;
    fn as_any(&self) -> &dyn Any;
}
