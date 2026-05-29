use crate::config::{AggregatorConfig, AggregatorTimingMode};
use futures::{StreamExt, stream::FuturesUnordered};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use trading_types::{TokenEvent, TokenTradeEvent};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kline {
    // metadata
    pub pubkey: String,
    pub interval_seconds: u32,
    pub open_time: i64,

    //  OHLCV
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,

    // additional fields
    pub n_events: u64,
}

pub struct KlineAggregator {
    kline: Kline,
}

impl KlineAggregator {
    pub fn new(pubkey: String, interval_seconds: u32) -> Self {
        Self {
            kline: Kline {
                pubkey,
                interval_seconds,
                open_time: -1,
                open: 0.0,
                high: f64::MIN,
                low: f64::MAX,
                close: 0.0,
                volume: 0.0,
                n_events: 0,
            },
        }
    }

    pub fn reset(&mut self, new_timestamp: i64) {
        self.kline = Kline {
            pubkey: self.kline.pubkey.clone(),
            interval_seconds: self.kline.interval_seconds,
            open_time: new_timestamp,
            open: self.kline.close,
            high: self.kline.close,
            low: self.kline.close,
            close: self.kline.close,
            volume: 0.0,
            n_events: 0,
        };
    }
}

pub struct Aggregator {
    /// maps pubkey -> KlineAggregator
    pub aggregators: Arc<
        lockfree::map::Map<
            String,
            Arc<
                atomic_refcell::AtomicRefCell<
                    lockfree::map::Map<u32, Arc<atomic_refcell::AtomicRefCell<KlineAggregator>>>,
                >,
            >,
        >,
    >,

    /// configured klines intervals
    pub intervals: Vec<u32>, // milliseconds

    /// how to align klines
    pub timing_mode: AggregatorTimingMode,

    /// async channel
    pub klines_tx: tokio::sync::mpsc::Sender<Kline>,
}

impl Aggregator {
    pub fn new(config: &AggregatorConfig, klines_tx: tokio::sync::mpsc::Sender<Kline>) -> Self {
        Self {
            aggregators: Arc::new(lockfree::map::Map::new()),
            intervals: config.intervals.to_vec(),
            timing_mode: config.timing_mode,
            klines_tx,
        }
    }

    pub async fn run(&mut self) -> anyhow::Result<()> {
        if self.timing_mode == AggregatorTimingMode::WallClock {
            // In wall clock mode, we need to maintain our own heartbeat
            tracing::debug!("Running in WallClock mode, starting interval timers...");

            let intervals = self.intervals.clone();
            let klines_tx = self.klines_tx.clone();
            let aggregators = self.aggregators.clone();

            tokio::spawn(async move {
                tokio::select! {
                    _ = async {
                        // idle loop to keep the task alive
                        loop {
                            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                            tracing::debug!("Aggregator is alive, waiting for events...");
                        }
                    } => {
                        tracing::debug!("Aggregator task completed, exiting...");
                    }

                    _ = {
                        let intervals = intervals.clone();
                        let aggregators = aggregators.clone();
                        let klines_tx = klines_tx.clone();
                        let mut interval_timers = intervals
                            .iter()
                            .map(|&interval| {
                                (
                                    tokio::time::interval(std::time::Duration::from_millis(interval as u64)),
                                    interval,
                                )
                            })
                             .collect::<Vec<_>>();

                        async move {
                            let mut futures: FuturesUnordered<_> = interval_timers
                                .iter_mut()
                                .map(|(timer, interval)| {
                                    let aggregators = aggregators.clone();
                                    let klines_tx = klines_tx.clone();

                                    async move { loop {
                                        timer.tick().await;
                                        tracing::debug!("Interval timer ticked for interval: {}", interval);

                                        // Emit the kline for this interval
                                        for symbol_aggregators in aggregators.iter() {
                                            let symbol = &symbol_aggregators.0;

                                            let aggregators_map = symbol_aggregators.1.borrow();

                                            if let Some(interval_aggregator) = aggregators_map.get(&interval) {
                                                let mut aggregator_ref = interval_aggregator.1.borrow_mut();

                                                if aggregator_ref.kline.open_time != -1 {
                                                    tracing::debug!(
                                                        "Emitting kline for symbol: {}, interval: {}",
                                                        symbol,
                                                        interval
                                                    );
                                                    let kline = aggregator_ref.kline.clone();
                                                    if let Err(e) = klines_tx.try_send(kline) {
                                                        tracing::error!(?e, "Failed to send kline to channel");
                                                    }
                                                }

                                                let open_time = aggregator_ref.kline.open_time; // avoid mixed mut borrow

                                                // Reset the kline for the next interval
                                                aggregator_ref.reset(open_time + (*interval as i64) * 1000);
                                            }
                                        }
                                    }}
                                })
                    .collect();

                while let Some(_) = futures.next().await {
                    // Each future will handle its own timer tick and kline emission
                }}} => {
                    //tracing::debug!("Interval timers completed, waiting for next tick...");
                }}
            }).await?;
        } else {
            // dummy task to keep the aggregator alive
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    tracing::debug!("Aggregator is alive, waiting for events...");
                }
            })
            .await?;
        }

        Ok(())
    }

    /// helper fn to lookup inside internal state by  pubkey/interval
    pub fn get_or_create(
        &mut self,
        pubkey: String,
        interval_millis: u32,
    ) -> Arc<atomic_refcell::AtomicRefCell<KlineAggregator>> {
        let symbol_aggregators = self
            .aggregators
            .iter()
            .find(|xyz| xyz.0 == pubkey)
            .map(|xyz| xyz.1.clone());

        if symbol_aggregators.is_none() {
            self.aggregators.insert(
                pubkey.clone(),
                Arc::new(atomic_refcell::AtomicRefCell::new(lockfree::map::Map::new())),
            );
        }

        let symbol_aggregators = symbol_aggregators.unwrap();

        return if let Some(interval_aggregator) = symbol_aggregators.borrow().get(&interval_millis)
        {
            interval_aggregator.1.clone()
        } else {
            let new_aggregator = KlineAggregator::new(pubkey, interval_millis);
            let new_aggregator_arc = Arc::new(atomic_refcell::AtomicRefCell::new(new_aggregator));

            symbol_aggregators
                .borrow_mut()
                .insert(interval_millis, new_aggregator_arc.clone());

            new_aggregator_arc
        };
    }

    pub fn process_event(&mut self, event: &TokenEvent) {
        let (ts, mint, qty) = match event {
            TokenEvent::Buy(buy) => {
                let ts = buy.timestamp().timestamp_millis();
                let mint = buy.base_token_mint().to_string();
                let qty = match buy {
                    TokenTradeEvent::PumpFun(event) => event.sol_amount.unwrap_or(0.0),
                    TokenTradeEvent::RayAMMv4(event) => {
                        match event.direction {
                            // Selling the base token (input)
                            trading_types::RayAMMv4TradeSwapDirection::BaseIn => {
                                event.qty_out as f64
                            }
                            // Buying the base token (output)
                            trading_types::RayAMMv4TradeSwapDirection::BaseOut => {
                                event.qty_in as f64
                            }
                        }
                    }
                    TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                        if met_dlmmtrade_event.is_base_in() {
                            met_dlmmtrade_event.qty_out as f64
                        } else {
                            met_dlmmtrade_event.qty_in as f64
                        }
                    }
                };
                (ts, mint, qty)
            }
            TokenEvent::Sell(sell) => {
                let ts = sell.timestamp().timestamp_millis();
                let mint = sell.base_token_mint().to_string();
                let qty = match sell {
                    TokenTradeEvent::PumpFun(event) => event.sol_amount.unwrap_or(0.0),
                    TokenTradeEvent::RayAMMv4(event) => {
                        match event.direction {
                            // Selling the base token (input)
                            trading_types::RayAMMv4TradeSwapDirection::BaseIn => {
                                event.qty_in as f64
                            }
                            // Buying the base token (output)
                            trading_types::RayAMMv4TradeSwapDirection::BaseOut => {
                                event.qty_out as f64
                            }
                        }
                    }
                    TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                        if met_dlmmtrade_event.is_base_in() {
                            met_dlmmtrade_event.qty_in as f64
                        } else {
                            met_dlmmtrade_event.qty_out as f64
                        }
                    }
                };
                (ts, mint, qty)
            }
            TokenEvent::Swap(swap) => {
                let ts = swap.timestamp().timestamp_millis();
                let mint = swap.base_token_mint().to_string();
                let qty = match swap {
                    TokenTradeEvent::PumpFun(event) => event.sol_amount.unwrap_or(0.0),
                    TokenTradeEvent::RayAMMv4(event) => {
                        match event.direction {
                            // Selling the base token (input)
                            trading_types::RayAMMv4TradeSwapDirection::BaseIn => {
                                event.qty_in as f64
                            }
                            // Buying the base token (output)
                            trading_types::RayAMMv4TradeSwapDirection::BaseOut => {
                                event.qty_out as f64
                            }
                        }
                    }
                    TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                        if met_dlmmtrade_event.is_base_in() {
                            met_dlmmtrade_event.qty_in as f64
                        } else {
                            met_dlmmtrade_event.qty_out as f64
                        }
                    }
                };
                (ts, mint, qty)
            }
            TokenEvent::Create(create) => {
                let ts = create.timestamp.timestamp_millis();
                let mint = create.mint.clone();
                let qty = create.initial_buy;
                (ts, mint, qty)
            }
        };

        for interval in self.intervals.clone().iter() {
            // interval unit is milliseconds
            let aggregator = self.get_or_create(mint.clone(), *interval);
            let mut aggregator_ref = aggregator.borrow_mut();

            if self.timing_mode == AggregatorTimingMode::Slot {
                if aggregator_ref.kline.open_time == -1 {
                    // First event, initialize the kline
                    aggregator_ref.reset(ts);
                } else {
                    if ts >= aggregator_ref.kline.open_time + (*interval as i64) * 1000 {
                        // New interval, reset the kline
                        aggregator_ref.reset(ts);
                        // emit the previous kline
                        let kline = aggregator_ref.kline.clone();
                        if let Err(e) = self.klines_tx.try_send(kline) {
                            tracing::error!(?e, "Failed to send kline to channel");
                        }
                        continue; // Skip to the next event
                    }
                }
            }

            // Update the kline with the new event
            aggregator_ref.kline.close = qty;
            aggregator_ref.kline.high = qty.max(aggregator_ref.kline.high);
            aggregator_ref.kline.low = qty.min(aggregator_ref.kline.low);
            aggregator_ref.kline.volume += qty;
            aggregator_ref.kline.n_events += 1;
        }
    }
}
