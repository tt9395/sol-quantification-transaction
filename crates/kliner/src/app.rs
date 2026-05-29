use std::sync::Arc;

use crate::{aggregator::Kline, config::AppConfig};
use futures_util::{StreamExt, TryStreamExt};
use trading_types::TokenEvent;

pub struct App {
    pub config: AppConfig,
    pub registry: prometheus::Registry,
}

impl App {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            registry: prometheus::Registry::new(),
        }
    }

    pub async fn run(&mut self) -> anyhow::Result<()> {
        // Start metrics server
        super::metrics::start_metrics_server(
            self.registry.clone(),
            self.config.metrics.as_ref().and_then(|m| m.port),
        );

        tracing::info!("Starting application with config: {:?}", self.config);

        let redis_client = redis::Client::open(self.config.redis.url.clone())?;

        // sub to channels
        let (mut redis_sink, mut redis_stream) = redis_client.get_async_pubsub().await?.split();
        redis_sink
            .subscribe(
                &self
                    .config
                    .redis
                    .channels
                    .iter()
                    .map(|c| c.name.clone())
                    .collect::<Vec<_>>(),
            )
            .await?;

        // Set up aggregator with channels
        let (agg_klines_tx, mut agg_klines_rx) = tokio::sync::mpsc::channel::<Kline>(100);
        let aggregator = Arc::new(atomic_refcell::AtomicRefCell::new(
            super::aggregator::Aggregator::new(&self.config.aggregator, agg_klines_tx.clone()),
        ));

        // Spawn a task to publish klines to Redis
        let (pub_klines_tx, mut pub_klines_rx) = tokio::sync::mpsc::channel::<Kline>(100);
        let pub_method = self.config.redis.pub_method.clone();
        let pub_streams_maxlen = self.config.redis.pub_streams_maxlen.unwrap_or(0xFFFF);
        let redis_pub_task = tokio::spawn(async move {
            let mut redis_conn = redis_client
                .get_multiplexed_async_connection()
                .await
                .unwrap();
            while let Some(kline) = pub_klines_rx.recv().await {
                let stream = format!("kline:{}", kline.pubkey);
                if let Ok(payload) = serde_json::to_string(&kline) {
                    if pub_method == crate::config::RedisConfigPubMethod::PubSub {
                        // Use Redis Pub/Sub
                        let _: () = redis::cmd("PUBLISH")
                            .arg(&stream) // Use the stream name based on the pubkey
                            .arg(&payload) // The serialized kline as the message
                            .query_async(&mut redis_conn)
                            .await
                            .map_err(|err| {
                                tracing::error!("Failed to publish kline to Redis: {}", err);
                                ()
                            })
                            .unwrap();
                    } else {
                        let _: () = redis::cmd("XADD")
                            .arg(&stream) // Use the stream name based on the pubkey
                            .arg("*") // Use * to let Redis generate a timestamp
                            .arg(&payload) // The serialized kline as the message
                            .query_async(&mut redis_conn)
                            .await
                            .map_err(|err| {
                                tracing::error!("Failed to publish kline to Redis: {}", err);
                                ()
                            })
                            .unwrap();
                        if pub_streams_maxlen > 0 {
                            let _: () = redis::cmd("XTRIM")
                                .arg(&stream) // Use the stream name based on the pubkey
                                .arg("MAXLEN")
                                .arg(pub_streams_maxlen.to_string())
                                .query_async(&mut redis_conn)
                                .await
                                .map_err(|err| {
                                    tracing::error!("Failed to trim Redis stream: {}", err);
                                    ()
                                })
                                .unwrap();
                        }
                    }
                }
            }
        });

        // Main event loop
        tokio::select! {
            _ = async {
                let aggregator = aggregator.clone();
                while let Some(msg) = redis_stream.next().await {

                    // let _channel = msg.get_channel_name().to_string();
                    let payload: String = msg.get_payload().unwrap_or_default();

                    let token_event = match serde_json::from_str::<TokenEvent>(&payload) {
                        Ok(event) => event,
                        Err(e) => {
                            tracing::error!(?e, "Failed to deserialize kline from Redis message");
                            continue;
                        }
                    };

                    aggregator.borrow_mut().process_event(&token_event);
                    //aggregator.process_event(&token_event);
                }
            } => {
                tracing::info!("Redis message receiver stopped");
            }

            kline = agg_klines_rx.recv() => {
                if let Some(kline) = kline {
                    tracing::debug!(?kline, "Received kline");
                pub_klines_tx
                .send(kline.clone())
                .await
                .expect("Failed to send kline to publisher");
                }
            }

            _ = async {
                let aggregator  = aggregator.clone();
                aggregator.borrow_mut().run().await.unwrap_or_else(|e| {
                    tracing::error!(?e, "Aggregator core encountered an error");
                });
            } => {
                tracing::info!("Aggregator stopped");
            }

        }

        drop(agg_klines_tx);
        redis_pub_task.await.expect("Failed to join pub task");

        Ok(())
    }
}
