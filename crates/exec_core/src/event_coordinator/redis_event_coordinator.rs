use anyhow::Result;
use chrono::TimeDelta;

use super::GenericEventCoordinator;
use crate::event_source::RedisEventSource;

pub async fn create_redis_event_coordinator(
    redis_url: &str,
    queue_key: String,
    frequency: TimeDelta,
) -> Result<GenericEventCoordinator> {
    let redis_source = RedisEventSource::new(redis_url, queue_key).await?;
    Ok(GenericEventCoordinator::new(
        Box::new(redis_source),
        frequency,
    ))
}
