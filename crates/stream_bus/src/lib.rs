#![feature(let_chains)]

pub mod app;
pub mod config;
pub mod grpc;
pub mod metrics;
pub mod parser;
pub mod publisher;
pub mod redis_trade_consumer;
pub mod redis_tx_consumer;
pub mod redis_tx_retriever;
#[cfg(test)]
mod redis_tx_retriever_test;

pub use app::App;
pub use config::AppConfig;
pub use grpc::{GrpcDataSubscriptionManager, GrpcSubscriptionConfig, TransactionData};
pub use parser::{ParserConfig, TransactionParser};
