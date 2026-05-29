use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use trading_types::{EventType, KLineInterval};

/// Special subscription types for subscribing to all events
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SpecialSubscription {
    /// Subscribe to all events
    All,
    /// Subscribe to all PumpFun events
    AllPumpFun,
    /// Subscribe to all Raydium events
    AllRaydium,
}

impl SpecialSubscription {
    /// Parse a mint string into a special subscription if applicable
    pub fn from_mint(mint: &str) -> Option<Self> {
        match mint.to_lowercase().as_str() {
            "all" => Some(Self::All),
            "all_pumpfun" => Some(Self::AllPumpFun),
            "all_raydium" => Some(Self::AllRaydium),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionRequest {
    pub mints: Vec<String>,
    pub event_types: Vec<EventType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kline_intervals: Option<Vec<KLineInterval>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionOp {
    Subscribe,
    Unsubscribe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscriptionMessage {
    pub op: SubscriptionOp,
    pub params: SubscriptionRequest,
}

/// Internal representation of a client's subscriptions
#[derive(Debug, Clone, Default)]
pub struct ClientSubscription {
    pub mints: HashSet<String>,
    pub event_types: HashSet<EventType>,
    pub kline_intervals: HashSet<KLineInterval>,
    pub special_subscriptions: HashSet<SpecialSubscription>,
}

impl ClientSubscription {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply a subscription operation to update the client's subscriptions
    pub fn apply_subscription(&mut self, op: SubscriptionOp, request: SubscriptionRequest) {
        match op {
            SubscriptionOp::Subscribe => {
                for mint in request.mints {
                    // Check if this is a special subscription
                    if let Some(special) = SpecialSubscription::from_mint(&mint) {
                        self.special_subscriptions.insert(special);
                    } else {
                        self.mints.insert(mint);
                    }
                }
                for event_type in request.event_types {
                    self.event_types.insert(event_type);
                }
                if let Some(intervals) = request.kline_intervals {
                    for interval in intervals {
                        self.kline_intervals.insert(interval);
                    }
                }
            }
            SubscriptionOp::Unsubscribe => {
                for mint in request.mints {
                    // Check if this is a special subscription
                    if let Some(special) = SpecialSubscription::from_mint(&mint) {
                        self.special_subscriptions.remove(&special);
                    } else {
                        self.mints.remove(&mint);
                    }
                }
                for event_type in request.event_types {
                    self.event_types.remove(&event_type);
                }
                if let Some(intervals) = request.kline_intervals {
                    for interval in intervals {
                        self.kline_intervals.remove(&interval);
                    }
                }
            }
        }
    }

    /// Check if a client should receive a trade event for a given mint
    pub fn should_receive_trade(&self, mint: &str) -> bool {
        if !self.event_types.contains(&EventType::Trade) {
            return false;
        }
        
        // Check special subscriptions first
        if self.special_subscriptions.contains(&SpecialSubscription::All) {
            return true;
        }
        
        // Check regular mint subscription
        self.mints.contains(mint)
    }
    
    /// Check if a client should receive a trade event for a specific DEX
    pub fn should_receive_trade_for_dex(&self, mint: &str, is_pumpfun: bool) -> bool {
        if !self.event_types.contains(&EventType::Trade) {
            return false;
        }
        
        // Check special subscriptions
        if self.special_subscriptions.contains(&SpecialSubscription::All) {
            return true;
        }
        
        if is_pumpfun && self.special_subscriptions.contains(&SpecialSubscription::AllPumpFun) {
            return true;
        }
        
        if !is_pumpfun && self.special_subscriptions.contains(&SpecialSubscription::AllRaydium) {
            return true;
        }
        
        // Check regular mint subscription
        self.mints.contains(mint)
    }

    /// Check if a client should receive a K-line event for a given mint and interval
    pub fn should_receive_kline(&self, mint: &str, interval: KLineInterval) -> bool {
        if !self.event_types.contains(&EventType::KLine) {
            return false;
        }
        
        if !self.kline_intervals.contains(&interval) {
            return false;
        }
        
        // Check special subscriptions first
        if self.special_subscriptions.contains(&SpecialSubscription::All) {
            return true;
        }
        
        // For K-lines, we don't distinguish between DEXes in special subscriptions
        // since K-lines are aggregated data
        if self.special_subscriptions.contains(&SpecialSubscription::AllPumpFun) 
            || self.special_subscriptions.contains(&SpecialSubscription::AllRaydium) {
            return true;
        }
        
        // Check regular mint subscription
        self.mints.contains(mint)
    }
}