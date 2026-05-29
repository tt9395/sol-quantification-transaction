use prometheus::{
    Counter, CounterVec, Encoder, IntGaugeVec, Registry, opts, register_counter_vec_with_registry,
    register_counter_with_registry, register_int_gauge_vec_with_registry,
};
use tokio::task::JoinHandle;
use warp::Filter;

pub fn start_metrics_server(registry: Registry, port: Option<u16>) -> JoinHandle<()> {
    let metrics_route = warp::path!("metrics").and_then(move || {
        let registry = registry.clone();
        async move {
            let mut buffer = Vec::new();
            let encoder = prometheus::TextEncoder::new();
            encoder.encode(&registry.gather(), &mut buffer).unwrap();
            Ok::<_, warp::Rejection>(String::from_utf8(buffer).unwrap())
        }
    });

    let metrics_port = port.unwrap_or_else(|| {
        std::env::var("METRICS_PORT")
            .map(|p| p.parse::<u16>().expect("Invalid METRICS_PORT"))
            .unwrap_or(9091)
    });

    tokio::spawn(warp::serve(metrics_route).run(([0, 0, 0, 0], metrics_port)))
}
pub struct Metrics {
    /// Counter for processed transactions
    pub transactions_processed: Counter,
    /// Counter for transaction send failures with labels
    pub send_failures: CounterVec,
    /// Gauge for active subscriptions per DEX
    pub active_subns: IntGaugeVec,
    /// Counter for messages forwarded to clients
    pub messages_forwarded: CounterVec,
    /// Gauge for total number of unique mint subscriptions
    pub client_mint_subscriptions: IntGaugeVec,
    /// Gauge for total number of event type subscriptions
    pub client_event_types: IntGaugeVec,
    /// Gauge for total number of kline interval subscriptions
    pub client_kline_intervals: IntGaugeVec,
}

impl Metrics {
    /// Creates a new Metrics instance and registers it with the provided registry
    pub fn new(registry: &Registry) -> Self {
        let transactions_processed = register_counter_with_registry!(
            opts!(
                "ws_pusher_transactions_processed",
                "Total number of transactions processed"
            ),
            registry,
        )
        .expect("Failed to create transactions_processed counter");

        let send_failures = register_counter_vec_with_registry!(
            opts!(
                "ws_pusher_send_failures",
                "Number of failures when relaying transactions"
            ),
            &["reason"],
            registry,
        )
        .expect("Failed to create send_failures counter vec");

        let active_subns = register_int_gauge_vec_with_registry!(
            opts!(
                "ws_pusher_active_subscriptions",
                "Number of active subscriptions per DEX"
            ),
            &["dex"],
            registry,
        )
        .expect("Failed to create active_subns gauge vec");

        let messages_forwarded = register_counter_vec_with_registry!(
            opts!(
                "ws_pusher_messages_forwarded",
                "Number of messages forwarded to clients"
            ),
            &["event_type", "channel"],
            registry,
        )
        .expect("Failed to create messages_forwarded counter vec");

        let client_mint_subscriptions = register_int_gauge_vec_with_registry!(
            opts!(
                "ws_pusher_client_mint_subscriptions",
                "Total number of unique mint subscriptions"
            ),
            &[],
            registry,
        )
        .expect("Failed to create client_mint_subscriptions gauge vec");

        let client_event_types = register_int_gauge_vec_with_registry!(
            opts!(
                "ws_pusher_client_event_types",
                "Total number of event type subscriptions"
            ),
            &[],
            registry,
        )
        .expect("Failed to create client_event_types gauge vec");

        let client_kline_intervals = register_int_gauge_vec_with_registry!(
            opts!(
                "ws_pusher_client_kline_intervals",
                "Total number of kline interval subscriptions"
            ),
            &[],
            registry,
        )
        .expect("Failed to create client_kline_intervals gauge vec");

        Self {
            transactions_processed,
            send_failures,
            active_subns,
            messages_forwarded,
            client_mint_subscriptions,
            client_event_types,
            client_kline_intervals,
        }
    }
}
