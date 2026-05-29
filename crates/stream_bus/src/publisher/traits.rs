use anyhow::Result;
use async_trait::async_trait;
use trading_types::TokenEvent;

#[async_trait]
pub trait RedisPublisher: Send + Sync {
    async fn publish(&self, event: TokenEvent) -> Result<()>;

    fn name(&self) -> &str;
}
