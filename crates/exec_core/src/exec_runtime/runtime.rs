use std::sync::Arc;

use anyhow::Result;
use prometheus::Registry;
use tracing::{debug, error, info};
use trading_types::TokenEvent;

use crate::{
    domain::SystemEvent,
    event_coordinator::{EventCoordinator, EventCoordinatorError},
    execution::{ExecutionEvent, OrderExecutor},
    notifier::Notifier,
    position::PositionManager,
    signal::{SignalGenerator, TradableSignal},
    exec_runtime::{PositionHandler, TradeServerMetrics},
};

pub struct TradeServer {
    event_coordinator: Arc<dyn EventCoordinator>,
    signal_generators: Vec<Box<dyn SignalGenerator>>,
    signal_notifier: Arc<dyn Notifier>,
    position_handler: PositionHandler,
    order_executor: Arc<dyn OrderExecutor + Send + Sync>,
    metrics: Arc<TradeServerMetrics>,
}

impl TradeServer {
    pub fn new(
        event_coordinator: Arc<dyn EventCoordinator>,
        signal_generators: Vec<Box<dyn SignalGenerator>>,
        signal_notifier: Arc<dyn Notifier>,
        position_manager: Arc<dyn PositionManager>,
        order_executor: Arc<dyn OrderExecutor + Send + Sync>,
        pnl_threshold: f64,
        stop_loss_threshold: f64,
        max_sell_failures: u32,
        registry: Registry,
    ) -> Self {
        let metrics = Arc::new(TradeServerMetrics::new(&registry));

        let position_handler = PositionHandler::new(
            Arc::clone(&position_manager),
            Arc::clone(&order_executor),
            Arc::clone(&signal_notifier),
            Arc::clone(&event_coordinator),
            pnl_threshold,
            stop_loss_threshold,
            Some(Arc::clone(&metrics)),
            max_sell_failures,
        );

        Self {
            event_coordinator,
            signal_generators,
            signal_notifier,
            position_handler,
            order_executor,
            metrics,
        }
    }

    /// Runs the main trade server loop that:
    /// 1. Fetches the next event from the event coordinator
    /// 2. Processes the event by:
    ///    - Handling Position and Execution events directly
    ///    - Generating and processing signals from all signal generators
    /// 3. For each generated signal:
    ///    - Notifies about the signal
    ///    - Generates and executes orders through the position manager
    ///    - Enqueues as a new SystemEvent::Signal
    /// 4. Handles errors at each step with appropriate logging
    /// 5. On NoMoreEvents error:
    ///    - Gracefully exits the loop
    ///
    /// The loop continues until there are no more events or an unrecoverable error occurs.
    /// Returns Ok(()) when the event stream is exhausted or Err if an unrecoverable error occurs.
    pub async fn run(&mut self) -> Result<()> {
        // Initialize position metrics
        self.position_handler.update_position_metrics().await;

        loop {
            match self.event_coordinator.next_event().await {
                Ok(event) => {
                    let start_time = std::time::Instant::now();

                    // Track token events before processing
                    if let SystemEvent::Token(token_event) = &event {
                        match token_event {
                            TokenEvent::Buy(_) => {
                                self.metrics.token_events.with_label_values(&["buy"]).inc();
                            }
                            TokenEvent::Sell(_) => {
                                self.metrics.token_events.with_label_values(&["sell"]).inc();
                            }
                            TokenEvent::Create(_) => {
                                self.metrics
                                    .token_events
                                    .with_label_values(&["create"])
                                    .inc();
                            }
                            TokenEvent::Swap(_) => {
                                self.metrics.token_events.with_label_values(&["swap"]).inc();
                            }
                        }
                    }

                    self.process_event(event).await?;
                    let duration_ms = start_time.elapsed().as_millis() as f64;
                    self.metrics.execution_latency.observe(duration_ms);
                }
                Err(e) => {
                    if self.handle_coordinator_error(e).await? {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// Process a single system event
    async fn process_event(&mut self, event: SystemEvent) -> Result<()> {
        // Update price data from trade events
        if let SystemEvent::Token(token_event) = &event {
            match token_event {
                TokenEvent::Buy(trade) | TokenEvent::Sell(trade) => {
                    self.order_executor.handle_token_trade(trade).await?;

                    // Update position prices from trade events
                    if let Some(price) = trade.spot_price() {
                        self.position_handler
                            .update_price(
                                &trade.base_token_mint(),
                                price,
                                trade.base().timestamp,
                            )
                            .await?;
                    }
                }
                _ => {}
            }
        }

        // Handle specialized events first
        match &event {
            SystemEvent::Position(position_event) => {
                self.position_handler
                    .handle_position_event(position_event)
                    .await?;
            }
            SystemEvent::Timer(timer_event) => {
                self.position_handler
                    .handle_timer_event(timer_event)
                    .await?;
            }
            SystemEvent::Execution(execution_event) => {
                // Track execution events
                match execution_event {
                    ExecutionEvent::OrderFilled { .. } => {
                        self.metrics
                            .orders_executed
                            .with_label_values(&["market_order", "filled"])
                            .inc();
                    }
                    ExecutionEvent::OrderRejected { .. } => {
                        self.metrics
                            .orders_executed
                            .with_label_values(&["market_order", "rejected"])
                            .inc();
                    }
                }

                self.position_handler
                    .handle_execution_event(execution_event)
                    .await?;
            }
            _ => {}
        }

        self.generate_and_process_signals(&event).await?;
        Ok(())
    }

    /// Generate and process signals for an event
    async fn generate_and_process_signals(&mut self, event: &SystemEvent) -> Result<()> {
        // Collect all signals first to avoid multiple mutable borrows
        let mut all_signals: Vec<Box<dyn TradableSignal>> = Vec::new();

        // First pass: generate all signals and collect errors
        let mut errors = Vec::new();
        for (idx, signal_generator) in self.signal_generators.iter_mut().enumerate() {
            match signal_generator.generate_signal(event).await {
                Ok(signals) => {
                    debug!(
                        generator_idx = idx,
                        signals_count = signals.len(),
                        "Generated signals from generator"
                    );
                    all_signals.extend(signals);
                }
                Err(e) => errors.push(e),
            }
        }

        debug!(
            total_signals = all_signals.len(),
            "Collected signals from all generators"
        );

        // Handle any errors after the mutable borrow is done
        for error in errors {
            if let Err(e) = self.handle_signal_generation_error(error) {
                error!("Error in signal generation: {:?}", e);
                continue;
            }
        }

        // Second pass: process all signals
        for signal in all_signals {
            info!(
                signal_type = signal.signal_type(),
                signal_id = signal.signal_id(),
                "Processing single signal"
            );
            if let Err(e) = self.process_single_signal(signal).await {
                error!("Error processing signal: {:?}", e);
                continue;
            }
        }

        Ok(())
    }

    /// Process a single generated signal
    async fn process_single_signal(&mut self, signal: Box<dyn TradableSignal>) -> Result<()> {
        let signal_type_label = signal.signal_type().to_string();

        // Increment signal processed metric
        self.metrics
            .signals_processed
            .with_label_values(&[signal_type_label.as_str()])
            .inc();

        // Notify if the signal is Notifiable
        if let Some(notifiable_signal) = signal.as_notifiable() {
            let notifier = self.signal_notifier.clone();
            tokio::spawn(async move {
                info!(signal = signal_type_label, "Notifying signal");
                if let Err(e) = notifier.notify(notifiable_signal.as_ref()).await {
                    error!("Failed to notify signal: {:?}", e);
                }
            });
        }

        // Handle the signal using PositionHandler
        if let Err(e) = self.position_handler.handle_signal(signal.as_ref()).await {
            error!("Error handling signal in PositionHandler: {:?}", e);
        }

        Ok(())
    }

    /// Handle errors from signal generation
    fn handle_signal_generation_error(&self, error: anyhow::Error) -> Result<()> {
        Err(error)
    }

    /// Handle errors from the event coordinator
    async fn handle_coordinator_error(&mut self, error: anyhow::Error) -> Result<bool> {
        if let Some(EventCoordinatorError::NoMoreEvents) =
            error.downcast_ref::<EventCoordinatorError>()
        {
            info!("No more events, stopping trade server");
            Ok(true) // Signal to break the loop
        } else {
            error!("Failed to get next event: {:?}", error);
            Ok(false) // Continue the loop
        }
    }
}
