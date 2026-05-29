use serde::{Deserialize, Serialize};

/// High-level event types for WebSocket subscriptions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Trade,
    KLine,
}
