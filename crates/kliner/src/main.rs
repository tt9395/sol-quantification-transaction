use anyhow::{Context, Result, anyhow};
use clap::Parser;
use std::path::PathBuf;
use tracing_subscriber::fmt::format::FmtSpan;

#[derive(Parser)]
#[command(
    author,
    version,
    about,
    long_about = Some("Aggregate coin swaps in kline and publish them out")
)]
struct Cli {
    /// Path to YAML config file
    #[arg(short = 'c', value_name = "FILE")]
    config: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install default crypto provider");

    setup_logging();

    let cli = Cli::parse();

    let config_path = cli.config.ok_or(anyhow!(
        "Configuration file path is required. Use -c or --config to specify it."
    ))?;

    let config = kliner::config::AppConfig::from_file(&config_path)
        .with_context(|| format!("Failed to read configuration from {:?}", config_path))?;

    let mut app = kliner::app::App::new(config);

    app.run()
        .await
        .with_context(|| "Failed to run the application")?;

    Ok(())
}

pub fn setup_logging() {
    const ENABLE_SPAN_EVENTS: &str = "ENABLE_SPAN_EVENTS";
    let enable_span_events = std::env::var(ENABLE_SPAN_EVENTS)
        .map(|v| v.parse::<bool>().unwrap_or(false))
        .unwrap_or(false);

    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_current_span(true)
        .with_span_list(true)
        .with_span_events(if enable_span_events {
            FmtSpan::CLOSE
        } else {
            FmtSpan::NONE
        })
        .with_timer(tracing_subscriber::fmt::time::UtcTime::rfc_3339())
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
