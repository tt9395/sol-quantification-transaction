use std::sync::Arc;

use anyhow::Result;
use futures_util::future;
use prometheus::Registry;
use tokio::sync::broadcast;
use tracing::info;

use crate::{
    config::{AppConfig, RedisConfig},
    grpc::{GrpcDataSubscriptionManager, GrpcSubscriptionConfig, TransactionData},
    metrics,
    metrics::Metrics,
    parser::{MarketTrade, ParserConfig, TransactionParser},
    redis_trade_consumer::RedisTradeConsumer,
    redis_tx_consumer::RedisTxConsumer,
};

pub struct App {
    grpc_subscriber: GrpcDataSubscriptionManager,
    parser: TransactionParser,
    trade_rx: Option<broadcast::Receiver<MarketTrade>>,
    redis_config: RedisConfig,
    redis_persister: Option<RedisTxConsumer>,
    registry: Registry,
    metrics_port: Option<u16>,
    metrics: Arc<Metrics>,
}

impl App {
    pub fn new(
        app_config: &AppConfig,
        grpc_config: GrpcSubscriptionConfig,
        parser_config: ParserConfig,
    ) -> Self {
        let redis_config = app_config.redis.clone();
        let metrics_port = app_config.metrics.as_ref().and_then(|m| m.port);
        let registry = Registry::new();
        let metrics = Arc::new(Metrics::new(&registry));

        // Create broadcast channel for TransactionData
        let (grpc_tx_sender, _) = broadcast::channel::<TransactionData>(1000);
        // Create channels for communication between components
        let (trade_tx, _) = broadcast::channel::<MarketTrade>(1000); // Sender for parser
        let trade_rx = trade_tx.subscribe(); // Receiver for consumer(s)

        // Create GRPC subscriber with shared metrics
        let grpc_subscriber = GrpcDataSubscriptionManager::new(
            grpc_config,
            grpc_tx_sender.clone(),
            Arc::clone(&metrics),
        );

        // Create parser
        let parser_grpc_rx = grpc_tx_sender.subscribe();
        let parser = TransactionParser::new(parser_grpc_rx, trade_tx, parser_config);

        // Create Redis persister if enabled in config
        let redis_persister = if let Some(persist_config) = &app_config.persist_tx_redis {
            if persist_config.enabled {
                let persister_grpc_rx = grpc_tx_sender.subscribe();
                let persister = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(async {
                        RedisTxConsumer::new(
                            &redis_config.url,
                            persist_config.clone(),
                            persister_grpc_rx,
                        )
                        .await
                    })
                })
                .expect("Failed to create Redis Persister");
                Some(persister)
            } else {
                None
            }
        } else {
            None
        };

        Self {
            grpc_subscriber,
            parser,
            registry,
            trade_rx: Some(trade_rx),
            redis_config,
            metrics_port,
            redis_persister,
            metrics,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        info!("Starting application");

        // Create and start Redis consumer
        let trade_rx = self.trade_rx.take().expect("trade_rx should be available");
        let mut redis_consumer = RedisTradeConsumer::new(
            &self.redis_config.url,
            self.redis_config.queues.clone(),
            self.redis_config.streams.clone(),
            self.redis_config.pubsub.clone(),
            trade_rx,
            Arc::clone(&self.metrics),
        )
        .await?;

        // Start metrics server with configured port
        metrics::start_metrics_server(self.registry.clone(), self.metrics_port);

        // Start Redis persister task if enabled
        let persister_handle = if let Some(mut persister) = self.redis_persister.take() {
            Some(tokio::spawn(async move { persister.start().await }))
        } else {
            None
        };

        // Start all components concurrently
        tokio::select! {
            result = self.grpc_subscriber.start() => result?,
            result = self.parser.start() => result?,
            result = redis_consumer.start() => result?,
            res = async {
                match persister_handle {
                    Some(handle) => handle.await.map_err(anyhow::Error::from)?,
                    None => future::pending().await,
                }
            } => match res {
                Ok(_) => tracing::info!("Redis persister finished cleanly"),
                Err(e) => tracing::error!(error = ?e, "Redis persister task failed"),
            }
        }
        Ok(())
    }
}
