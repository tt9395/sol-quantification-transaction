use std::{fs, path::Path};

use anyhow::Result;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppConfig {
    pub grpc: GrpcConfig,
    pub pumpfun: PumpfunConfig,
    pub metrics: Option<MetricsConfig>,
    pub redis: RedisConfig,
    pub persist_tx_redis: Option<PersistTxRedisConfig>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct PersistTxRedisConfig {
    pub enabled: bool,
    pub environment: String,
    pub ttl_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RedisConfig {
    pub url: String,
    pub queues: Vec<QueueConfig>,
    pub streams: Option<Vec<StreamConfig>>,
    pub pubsub: Option<PubsubConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct QueueConfig {
    pub name: String,
    pub max_length: usize,
}

#[derive(Debug, Deserialize, Clone)]
pub struct StreamConfig {
    pub name: String,
    pub max_length: Option<usize>,
    pub consumer_group: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PubsubConfig {
    pub channels: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ClickhouseConfig {
    pub url: String,
    pub user: String,
    pub password: String,
    pub db: String,
    pub table: String,
    pub batch_size: usize,
}

#[derive(Debug, Deserialize)]
pub struct MetricsConfig {
    pub port: Option<u16>,
}

#[derive(Debug, Deserialize)]
pub struct GrpcConfig {
    pub endpoint: String,
    pub x_token: Option<String>,
    pub program_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct PumpfunConfig {
    pub program_id: String,
    pub rpc_url: Option<String>,
}

impl AppConfig {
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let config_str = fs::read_to_string(path)?;
        let config = serde_yaml::from_str(&config_str)?;
        Ok(config)
    }
}
