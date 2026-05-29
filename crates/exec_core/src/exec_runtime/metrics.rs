use prometheus::{
    opts, register_counter_vec, register_gauge, register_histogram, CounterVec, Gauge, Histogram,
    Registry,
};

/// Metrics for tracking trade server performance and activity
pub struct TradeServerMetrics {
    /// Counter for signals processed, labeled by signal type
    pub signals_processed: CounterVec,
    /// Counter for orders executed
    pub orders_executed: CounterVec,
    /// Counter for position creation/closing events
    pub position_events: CounterVec,
    /// Gauge for current open positions
    pub open_positions: Gauge,
    /// Gauge for available SOL balance
    pub available_sol: Gauge,
    /// Gauge for total realized PnL
    pub realized_pnl: Gauge,
    /// Histogram for order execution latency
    pub execution_latency: Histogram,
    /// Counter for token events processed, labeled by event type
    pub token_events: CounterVec,
    /// Histogram for signal execution slot latency
    pub signal_execution_slot_latency: Histogram,
}

impl TradeServerMetrics {
    /// Creates and registers all metrics with the provided Prometheus registry
    ///
    /// # Arguments
    /// * `registry` - The Prometheus registry to register metrics with
    ///
    /// # Returns
    /// A new TradeServerMetrics instance
    pub fn new(registry: &Registry) -> Self {
        let signals_processed = register_counter_vec!(
            opts!(
                "trade_server_signals_processed",
                "Total number of signals processed"
            ),
            &["signal_type"]
        )
        .unwrap();

        let orders_executed = register_counter_vec!(
            opts!("trade_server_orders_executed", "Number of orders executed"),
            &["order_type", "result"]
        )
        .unwrap();

        let position_events = register_counter_vec!(
            opts!("trade_server_position_events", "Number of position events"),
            &["event_type"]
        )
        .unwrap();

        let open_positions = register_gauge!(opts!(
            "trade_server_open_positions",
            "Current number of open positions"
        ))
        .unwrap();

        let available_sol = register_gauge!(opts!(
            "trade_server_available_sol",
            "Current available SOL balance"
        ))
        .unwrap();

        let realized_pnl = register_gauge!(opts!(
            "trade_server_realized_pnl",
            "Total realized profit and loss in SOL"
        ))
        .unwrap();

        let execution_latency = register_histogram!(
            "trade_server_execution_latency_ms",
            "Latency for order execution in milliseconds",
            vec![10.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0]
        )
        .unwrap();

        let token_events = register_counter_vec!(
            opts!(
                "trade_server_token_events",
                "Number of token events processed"
            ),
            &["event_type"]
        )
        .unwrap();

        let signal_execution_slot_latency = register_histogram!(
            "trade_server_signal_execution_slot_latency",
            "Latency between signal slot and execution slot in slots",
            vec![0.0, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0]
        )
        .unwrap();

        // Register all metrics with the provided registry
        registry
            .register(Box::new(signals_processed.clone()))
            .unwrap();
        registry
            .register(Box::new(orders_executed.clone()))
            .unwrap();
        registry
            .register(Box::new(position_events.clone()))
            .unwrap();
        registry.register(Box::new(open_positions.clone())).unwrap();
        registry.register(Box::new(available_sol.clone())).unwrap();
        registry.register(Box::new(realized_pnl.clone())).unwrap();
        registry
            .register(Box::new(execution_latency.clone()))
            .unwrap();
        registry.register(Box::new(token_events.clone())).unwrap();
        registry
            .register(Box::new(signal_execution_slot_latency.clone()))
            .unwrap();

        Self {
            signals_processed,
            orders_executed,
            position_events,
            open_positions,
            available_sol,
            realized_pnl,
            execution_latency,
            token_events,
            signal_execution_slot_latency,
        }
    }
}
