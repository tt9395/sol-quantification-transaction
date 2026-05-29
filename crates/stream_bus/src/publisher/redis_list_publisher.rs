use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use redis::{aio::ConnectionManager, Client};
use tracing::debug;
use trading_types::TokenEvent;

use super::traits::RedisPublisher;
use crate::config::QueueConfig;

pub struct RedisListPublisher {
    conn_manager: ConnectionManager,
    queues: Vec<QueueConfig>,
}

impl RedisListPublisher {
    pub async fn new(redis_url: &str, queues: Vec<QueueConfig>) -> Result<Self> {
        let redis_client = Client::open(redis_url)?;
        let conn_manager = ConnectionManager::new(redis_client).await?;

        Ok(Self {
            conn_manager,
            queues,
        })
    }
}

#[async_trait]
impl RedisPublisher for RedisListPublisher {
    async fn publish(&self, event: TokenEvent) -> Result<()> {
        let json_str = self.convert_event_format(&event)?;

        let mut conn = self.conn_manager.clone();
        let mut pipe = redis::pipe();

        for queue in &self.queues {
            pipe.lpush(&queue.name, &json_str)
                .ltrim(&queue.name, 0, queue.max_length as isize - 1);

            debug!(queue_name = queue.name, "Added queue to Redis pipeline");
        }

        pipe.exec_async(&mut conn).await?;

        debug!("Successfully pushed event to all Redis queues");
        debug!(json_str, "Pushed event data");

        Ok(())
    }

    fn name(&self) -> &str {
        "RedisListPublisher"
    }
}

impl RedisListPublisher {
    fn convert_event_format(&self, event: &TokenEvent) -> Result<String> {
        serde_json::to_string(event)
            .with_context(|| format!("Failed to serialize trade event with payload: {:?}", event))
            .map_err(|e| anyhow!("{:#?}", e))
    }
}
