use std::{collections::VecDeque, sync::Mutex};

use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use tracing::{debug, error, info, instrument};
use trading_types::{TokenCreationEvent, TokenEvent, TokenTradeEvent, TradeEventType};

use super::EventCoordinatorError;
use crate::{
    domain::{SystemEvent, TimerEvent},
    event_coordinator::EventCoordinator,
    repo::{TokenCreationRepository, TokenTradeRepository},
};

pub struct BacktestEventCoordinatorState {
    creation_events: Vec<TokenCreationEvent>,
    trade_events: Vec<TokenTradeEvent>,
    creation_index: usize,
    trade_index: usize,
    next_timer: DateTime<Utc>,
    enqueued_events: VecDeque<SystemEvent>,
    end_time: Option<DateTime<Utc>>,
}

pub struct BacktestEventCoordinator {
    state: Mutex<BacktestEventCoordinatorState>,
    frequency: chrono::Duration,
    start_time: Option<DateTime<Utc>>,
}

impl BacktestEventCoordinator {
    pub fn new(
        frequency: chrono::Duration,
        start_time: Option<DateTime<Utc>>,
        end_time: Option<DateTime<Utc>>,
    ) -> Self {
        BacktestEventCoordinator {
            state: Mutex::new(BacktestEventCoordinatorState {
                creation_events: Vec::new(),
                trade_events: Vec::new(),
                creation_index: 0,
                trade_index: 0,
                next_timer: Utc::now(), // Placeholder, will be set in init
                enqueued_events: VecDeque::new(),
                end_time,
            }),
            frequency,
            start_time,
        }
    }

    pub async fn init(
        &self,
        creation_repo: &dyn TokenCreationRepository,
        trade_repo: &dyn TokenTradeRepository,
    ) -> Result<()> {
        info!("Initializing BacktestEventCoordinator");

        let mut state = self.state.lock().unwrap();
        info!(
            "Fetching token creation events from {:?} to {:?}",
            self.start_time, state.end_time
        );
        let creation_events = creation_repo
            .fetch_token_creation_events(self.start_time, state.end_time)
            .await?;

        info!(
            "Fetching token trade events from {:?} to {:?}",
            self.start_time, state.end_time,
        );
        let trade_events = trade_repo
            .fetch_token_trade_events(self.start_time, state.end_time)
            .await?;

        info!("Total creation events: {}", creation_events.len());
        info!("Total trade events: {}", trade_events.len());

        // Find the first real event timestamp for next_timer initialization
        let first_event_time = match (creation_events.first(), trade_events.first()) {
            (Some(creation), Some(trade)) => {
                std::cmp::min(creation.timestamp, trade.base().timestamp)
            }
            (Some(creation), None) => creation.timestamp,
            (None, Some(trade)) => trade.base().timestamp,
            (None, None) => {
                error!("No events available");
                return Err(anyhow::Error::msg("No events available"));
            }
        };

        // Find the last real event timestamp
        let last_real_time = match (creation_events.last(), trade_events.last()) {
            (Some(creation), Some(trade)) => {
                std::cmp::max(creation.timestamp, trade.base().timestamp)
            }
            (Some(creation), None) => creation.timestamp,
            (None, Some(trade)) => trade.base().timestamp,
            (None, None) => {
                error!("No events available");
                return Err(anyhow::Error::msg("No events available"));
            }
        };

        if state.end_time.is_none() {
            let new_end_time = last_real_time + self.frequency;
            info!(
                "Setting end_time to last event + observation window: {:?}",
                new_end_time
            );
            state.end_time = Some(new_end_time);
        }

        // Initialize next_timer to the earlier of:
        // 1. First event timestamp
        // 2. Start time (if specified)
        let next_timer = if let Some(start) = self.start_time {
            std::cmp::min(first_event_time, start)
        } else {
            first_event_time
        };

        info!("Initial timer set to: {}", next_timer);

        state.creation_events = creation_events;
        state.trade_events = trade_events;
        state.next_timer = next_timer;

        Ok(())
    }
}

#[async_trait]
impl EventCoordinator for BacktestEventCoordinator {
    async fn enqueue_event(&self, event: SystemEvent) -> Result<()> {
        self.state.lock().unwrap().enqueued_events.push_back(event);
        Ok(())
    }

    #[instrument(skip(self))]
    async fn next_event(&self) -> Result<SystemEvent> {
        let mut state = self.state.lock().unwrap();

        // First, check if there are any enqueued events
        if let Some(enqueued_event) = state.enqueued_events.pop_front() {
            return Ok(enqueued_event);
        }

        // Get the next possible event timestamps
        let next_creation_time = state
            .creation_events
            .get(state.creation_index)
            .map(|e| e.timestamp);

        let next_trade_time = state
            .trade_events
            .get(state.trade_index)
            .map(|e| e.base().timestamp);

        // Check if we've reached end_time
        let next_timer = if let Some(end_time) = state.end_time {
            if state.next_timer > end_time {
                None
            } else {
                Some(state.next_timer)
            }
        } else {
            Some(state.next_timer)
        };

        // Find the earliest timestamp among all possible next events
        let next_event_time = [next_timer, next_creation_time, next_trade_time]
            .into_iter()
            .flatten()
            .min();

        // Handle case where no more events exist
        let next_time = next_event_time.ok_or(EventCoordinatorError::NoMoreEvents)?;

        // Return the event corresponding to the earliest timestamp
        if next_time == state.next_timer {
            let _timer_span =
                tracing::debug_span!("timer_event", timestamp = %state.next_timer).entered();
            let event = SystemEvent::Timer(TimerEvent {
                timestamp: state.next_timer,
            });
            debug!("Generating timer event at {}", state.next_timer);
            state.next_timer += self.frequency;
            Ok(event)
        } else if Some(next_time) == next_creation_time {
            state.creation_index += 1;
            let creation_event = state.creation_events[state.creation_index - 1].clone();

            let _creation_span = tracing::debug_span!(
                "creation_event",
                mint = %creation_event.mint,
                symbol = %creation_event.symbol,
                timestamp = %creation_event.timestamp
            )
            .entered();

            debug!(
                "Generating token creation event at {} for {}, symbol: {}",
                creation_event.timestamp, creation_event.mint, creation_event.symbol,
            );
            Ok(SystemEvent::Token(TokenEvent::Create(creation_event)))
        } else {
            state.trade_index += 1;
            let trade_evt = state.trade_events[state.trade_index - 1].clone();
            let _trade_span = tracing::debug_span!(
                "trade_event",
                mint = %trade_evt.pumpFun().unwrap().mint,
                tx_type = ?trade_evt.base().tx_type,
                timestamp = %trade_evt.base().timestamp
            )
            .entered();
            match trade_evt.base().tx_type {
                TradeEventType::Buy => {
                    debug!(
                        "Generating buy trade event at {} for {}",
                        trade_evt.base().timestamp,
                        trade_evt.pumpFun().unwrap().mint
                    );
                    Ok(SystemEvent::Token(TokenEvent::Buy(trade_evt)))
                }
                TradeEventType::Sell => {
                    debug!(
                        "Generating sell trade event at {} for {}",
                        trade_evt.base().timestamp,
                        trade_evt.pumpFun().unwrap().mint
                    );
                    Ok(SystemEvent::Token(TokenEvent::Sell(trade_evt)))
                }
                _ => {
                    error!("Invalid trade event type encountered");
                    Err(anyhow::Error::msg("Invalid trade event type"))
                }
            }
        }
    }
}
