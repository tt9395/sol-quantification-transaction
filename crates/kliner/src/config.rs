use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Clone)]
pub struct ChannelConfig {
    pub name: String,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RedisConfigPubMethod {
    PubSub,  // use Redis Pub/Sub
    Streams, // use Redis Streams
}

#[derive(Debug, Deserialize, Clone)]
pub struct RedisConfig {
    pub url: String,
    pub channels: Vec<ChannelConfig>,
    pub pub_method: RedisConfigPubMethod,
    pub pub_streams_maxlen: Option<u32>, // (fuzzy) max length for Redis Streams
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetricsConfig {
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AggregatorTimingMode {
    WallClock, // align klines to wall clock time, maintains own heartbeat
    Slot,      // align klines to Solana-derived time
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "snake_case")]
pub struct AggregatorConfig {
    pub intervals: Vec<u32>,               // in seconds
    pub timing_mode: AggregatorTimingMode, // how to align klines
    pub max_age_seconds: u32, // in seconds of inactivity before a symbol is considered inactive
}

#[derive(Deserialize, Debug, Clone)]
pub struct AppConfig {
    pub aggregator: AggregatorConfig,
    pub metrics: Option<MetricsConfig>,
    pub redis: RedisConfig,
}

impl AppConfig {
    pub fn from_file<P: AsRef<std::path::Path>>(path: P) -> anyhow::Result<Self> {
        let config_str = std::fs::read_to_string(path)?;
        let config = serde_yaml::from_str(&config_str)?;
        Ok(config)
    }
}
