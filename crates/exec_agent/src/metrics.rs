use std::sync::Arc;

use anyhow::Result;
use prometheus::{
    CounterVec, Gauge, Opts, Registry, register_counter_vec_with_registry,
    register_gauge_with_registry,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum MetricsError {
    #[error("Prometheus registration error: {0}")]
    Prometheus(#[from] prometheus::Error),
}

#[derive(Clone, Debug)]
pub struct SniperSignalGeneratorMetrics {
    pub signals_generated: Arc<CounterVec>,
    pub wallets_blacklisted: Arc<Gauge>,
}

impl SniperSignalGeneratorMetrics {
    pub fn new(registry: &Registry) -> Result<Self, MetricsError> {
        let signals_generated_opts = Opts::new(
            "sniper_signals_generated",
            "Number of sniper signals generated",
        );
        let signals_generated =
            register_counter_vec_with_registry!(signals_generated_opts, &["status"], registry)?;

        let wallets_blacklisted_opts = Opts::new(
            "sniper_wallets_blacklisted_total",
            "Total number of wallets added to the blacklist by the signal generator",
        );
        let wallets_blacklisted =
            register_gauge_with_registry!(wallets_blacklisted_opts, registry)?;

        Ok(Self {
            signals_generated: Arc::new(signals_generated),
            wallets_blacklisted: Arc::new(wallets_blacklisted),
        })
    }
}

#[derive(Clone, Debug)]
pub struct WalletServiceMetrics {
    pub watched_wallets_count: Arc<Gauge>,
}

impl WalletServiceMetrics {
    pub fn new(registry: &Registry) -> Result<Self, MetricsError> {
        let watched_wallets_opts = Opts::new(
            "sniper_watched_wallets_count",
            "Number of wallets being watched",
        );
        let watched_wallets_count = register_gauge_with_registry!(watched_wallets_opts, registry)?;

        Ok(Self {
            watched_wallets_count: Arc::new(watched_wallets_count),
        })
    }
}
