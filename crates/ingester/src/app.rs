use crate::config::IngesterAppConfig;
use crate::error::Result;
use crate::models::ChRow;

pub struct IngesterApp {
    config: IngesterAppConfig,
    redis_conn: Option<redis::aio::ConnectionManager>,
}

impl IngesterApp {
    pub fn new(config: IngesterAppConfig) -> Self {
        Self {
            config,
            redis_conn: None,
        }
    }

    async fn next_event(&self) -> Result<Option<String>> {
        let result: Option<(String, String)> = redis::cmd("BRPOP")
            .arg(&self.config.redis.queues[0].name)
            .arg(1)
            .query_async(&mut self.redis_conn.as_ref().unwrap().clone())
            .await?;

        match result {
            Some((_, json_str)) => {
                tracing::debug!(
                    raw_json = %json_str,
                    "Received event from Redis"
                );
                Ok(Some(json_str))
            }
            None => Ok(None),
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        // Create and start Redis consumer
        let redis_client = redis::Client::open(self.config.redis.url.clone())?;
        self.redis_conn = Some(redis::aio::ConnectionManager::new(redis_client).await?);

        let ch_client = clickhouse::Client::default()
            .with_url(self.config.clickhouse.url.clone())
            .with_user(self.config.clickhouse.user.clone())
            .with_password(self.config.clickhouse.password.clone())
            .with_database(self.config.clickhouse.db.clone());

        let mut ch_inserter = ch_client.insert(&self.config.clickhouse.table)?;

        let mut ch_bathlen = 0;

        loop {
            ch_bathlen += 1;
            if ch_bathlen >= self.config.clickhouse.batch_size {
                tracing::info!(batch_len = ch_bathlen, "swapping out ch_inserter");

                let prev_ch_inserter;

                (prev_ch_inserter, ch_inserter) = (
                    ch_inserter,
                    ch_client.insert(&self.config.clickhouse.table)?,
                );

                tokio::spawn(async move {
                    prev_ch_inserter.end().await.unwrap_or_else(|e| {
                        tracing::error!(error = ?e, "ch-insert-error");
                    });
                    tracing::debug!("ch-insert-end");
                });

                ch_bathlen = 0;
            }

            match self.next_event().await {
                Ok(event) => {

                    if let Some(event) = event {

                        ch_inserter
                            .write(&ChRow {
                                ts: time::OffsetDateTime::now_utc(),
                                queue: self.config.redis.queues[0].name.clone(),
                                json: event,
                            })
                            .await
                            .unwrap_or_else(|e| {
                                tracing::error!(error = ?e, "ch-write-error");
                            });

                    }
                }
                Err(e) => {
                    tracing::error!(error = ?e, "failed to get next event");
                }
            }
        }
    }
}