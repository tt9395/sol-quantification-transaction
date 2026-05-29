use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use api_server::{config::AppConfig, metrics};
use clap::Parser;
use clickhouse::Row;
use serde::{Deserialize, Serialize};
use tracing_subscriber::{
    EnvFilter,
    fmt::{format::FmtSpan, time::UtcTime},
};
use warp::Filter;

const ENABLE_SPAN_EVENTS: &str = "ENABLE_SPAN_EVENTS";

static CH_CLIENT: once_cell::sync::Lazy<
    std::sync::Arc<tokio::sync::RwLock<Option<clickhouse::Client>>>,
> = once_cell::sync::Lazy::new(|| std::sync::Arc::new(tokio::sync::RwLock::new(None)));

#[derive(Parser)]
#[command(
    author,
    version,
    about,
    long_about = Some("Subscribes to Redis events and writes them to Clickhouse")
)]
struct Cli {
    /// Path to YAML config file
    #[arg(short = 'c', value_name = "FILE")]
    config: Option<PathBuf>,
}

#[derive(Debug, Row, Serialize, Deserialize)]
struct ChRow {
    //pub ts: DateTime<chrono::Utc>,
    #[serde(with = "clickhouse::serde::time::datetime")]
    pub ts: time::OffsetDateTime,
    pub queue: String,
    pub json: String,
}

struct App {
    config: AppConfig,
    registry: prometheus::Registry,
}

impl App {
    fn new(config: AppConfig) -> Self {
        Self {
            config,
            registry: prometheus::Registry::new(),
        }
    }

    async fn run(&mut self) -> Result<()> {
        metrics::start_metrics_server(
            self.registry.clone(),
            self.config.metrics.as_ref().and_then(|m| m.port),
        );

        // Initialize ClickHouse client
        let clickhouse_client = clickhouse::Client::default()
            .with_url(&self.config.clickhouse.url)
            .with_user(&self.config.clickhouse.user)
            .with_password(&self.config.clickhouse.password)
            .with_database(&self.config.clickhouse.db);

        // Set the global client
        {
            let mut client_guard = CH_CLIENT.write().await;
            *client_guard = Some(clickhouse_client);
        }

        // Create base path filter
        let base_path = self.config.base_path.clone().unwrap_or_default();

        let healthcheck_route = if base_path.is_empty() {
            warp::path!("healthcheck")
                .and(warp::get())
                .map(|| warp::reply::json(&"ok"))
                .boxed()
        } else {
            let base_path_healthcheck = base_path.clone();
            warp::path(base_path_healthcheck.trim_start_matches('/').to_owned())
                .and(warp::path!("healthcheck"))
                .and(warp::get())
                .map(|| warp::reply::json(&"ok"))
                .boxed()
        };

        // Clone CH_CLIENT for the trades route
        let ch_client = CH_CLIENT.clone();

        // New trades endpoint: GET /api/v1/trades/{mint}
        let trades_route = if base_path.is_empty() {
            warp::path!("api" / "v1" / "trades" / String)
                .and(warp::get())
                .and(warp::query::<api_server::models::trade::TradeQueryParams>())
                .and(warp::any().map(move || ch_client.clone()))
                .and_then(api_server::handlers::trades::get_trades)
                .boxed()
        } else {
            let ch_client_clone = ch_client.clone();
            warp::path(base_path.trim_start_matches('/').to_owned())
                .and(warp::path!("api" / "v1" / "trades" / String))
                .and(warp::get())
                .and(warp::query::<api_server::models::trade::TradeQueryParams>())
                .and(warp::any().map(move || ch_client_clone.clone()))
                .and_then(api_server::handlers::trades::get_trades)
                .boxed()
        };

        let routes = healthcheck_route
            .or(trades_route)
            .with(warp::log("api"))
            .boxed();

        let bind_sockaddr: std::net::SocketAddr = self
            .config
            .bind_url
            .parse()
            .context("Failed to parse bind URL")?;

        let (addr, server) =
            warp::serve(routes).bind_with_graceful_shutdown(bind_sockaddr, async {
                tokio::signal::ctrl_c()
                    .await
                    .expect("Failed to install Ctrl+C handler");
            });

        eprintln!("API server running at http://{}", addr);
        tracing::info!("API server running at http://{}", addr);

        server.await;

        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("api-server: failed to install rustls crypto provider");

    // Initialize logging
    setup_logging();

    // Parse command line arguments
    let cli = Cli::parse();

    // Get config from file or use defaults
    let config_path = cli.config.ok_or(anyhow!("Config file not provided"))?;

    // Parse the config file
    let config = AppConfig::from_file(&config_path).with_context(|| {
        format!(
            "Failed to read/parse config file: {}",
            config_path.display()
        )
    })?;

    // Create and run the app
    let mut app = App::new(config);
    app.run().await
}

pub fn setup_logging() {
    let enable_span_events = std::env::var(ENABLE_SPAN_EVENTS)
        .map(|v| v.parse::<bool>().unwrap_or(false))
        .unwrap_or(false);

    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::from_default_env())
        .with_current_span(true)
        .with_span_list(true)
        .with_span_events(if enable_span_events {
            FmtSpan::CLOSE
        } else {
            FmtSpan::NONE
        })
        .with_timer(UtcTime::rfc_3339())
        .flatten_event(true)
        .with_file(true)
        .with_line_number(true)
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_level(true)
        .finish();

    tracing::subscriber::set_global_default(subscriber).expect("Failed to set tracing subscriber");
}
