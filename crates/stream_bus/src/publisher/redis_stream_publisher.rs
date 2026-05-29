use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use redis::{aio::ConnectionManager, Client};
use tracing::debug;
use trading_types::TokenEvent;

use super::traits::RedisPublisher;
use crate::config::StreamConfig;

pub struct RedisStreamPublisher {
    conn_manager: ConnectionManager,
    streams: Vec<StreamConfig>,
}

impl RedisStreamPublisher {
    pub async fn new(redis_url: &str, streams: Vec<StreamConfig>) -> Result<Self> {
        let redis_client = Client::open(redis_url)?;
        let conn_manager = ConnectionManager::new(redis_client).await?;

        Ok(Self {
            conn_manager,
            streams,
        })
    }
}

#[async_trait]
impl RedisPublisher for RedisStreamPublisher {
    async fn publish(&self, event: TokenEvent) -> Result<()> {
        let json_str = self.convert_event_format(&event)?;
        let mut conn = self.conn_manager.clone();

        for stream in &self.streams {
            let mut cmd = redis::cmd("XADD");
            cmd.arg(&stream.name);

            // Add max length configuration if specified
            if let Some(max_length) = stream.max_length {
                cmd.arg("MAXLEN");
                cmd.arg("~"); // Use approximate trimming for better performance
                cmd.arg(max_length);
            }

            // Use "*" to auto-generate ID
            cmd.arg("*");

            // Add the event data as a field
            cmd.arg("data");
            cmd.arg(&json_str);

            // Add metadata fields
            cmd.arg("event_type");
            cmd.arg(get_event_type(&event));

            cmd.arg("timestamp");
            cmd.arg(chrono::Utc::now().to_rfc3339());

            let _: String = cmd
                .query_async(&mut conn)
                .await
                .with_context(|| format!("Failed to XADD to stream {}", stream.name))?;

            debug!(
                stream_name = stream.name,
                event_type = get_event_type(&event),
                "Successfully added event to Redis stream"
            );
        }

        Ok(())
    }

    fn name(&self) -> &str {
        "RedisStreamPublisher"
    }
}

impl RedisStreamPublisher {
    fn convert_event_format(&self, event: &TokenEvent) -> Result<String> {
        serde_json::to_string(event)
            .with_context(|| format!("Failed to serialize trade event with payload: {:?}", event))
            .map_err(|e| anyhow!("{:#?}", e))
    }
}

fn get_event_type(event: &TokenEvent) -> &'static str {
    match event {
        TokenEvent::Create(_) => "create",
        TokenEvent::Buy(_) => "buy",
        TokenEvent::Sell(_) => "sell",
        TokenEvent::Swap(_) => "swap",
    }
}
