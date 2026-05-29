mod app;
mod blacklist_service;
mod config;
mod metrics;
mod sig_gen;
#[cfg(test)]
mod sig_gen_test;
mod signal;
mod wallet_performance;
mod wallet_service;

use anyhow::Result;
use tracing_subscriber::{
    EnvFilter,
    fmt::{format::FmtSpan, time::UtcTime},
};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    setup_logging();

    // Run the application
    app::run().await
}

fn setup_logging() {
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::from_default_env())
        .with_current_span(true)
        .with_span_list(true)
        .with_timer(UtcTime::rfc_3339())
        .flatten_event(true)
        .with_file(true)
        .with_line_number(true)
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_level(true)
        .with_span_events(FmtSpan::CLOSE)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("Failed to set tracing subscriber");
}
