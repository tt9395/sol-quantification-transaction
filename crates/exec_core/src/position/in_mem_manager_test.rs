use std::{any::Any, option::Option};

use anyhow::Result;
use chrono::{DateTime, Utc};
use float_cmp::approx_eq;
use prometheus::Registry;
use solana_sdk::signature::Signature;
use tracing::debug;
use tracing_subscriber::EnvFilter;

use crate::{
    domain::TimerEvent,
    execution::order::{ExecutionEvent, OrderType},
    notifier::Notifiable,
    position::{errors::PositionError, InMemoryPositionManager, PositionEvent, PositionManager},
    signal::TradableSignal,
};

#[derive(Debug, Clone)]
struct MockSignal {
    mint: Option<String>,
    price: Option<f64>,
    timestamp: Option<DateTime<Utc>>,
    slot: Option<u64>,
}

impl TradableSignal for MockSignal {
    fn signal_id(&self) -> &str {
        "id"
    }

    fn signal_type(&self) -> &str {
        "mock"
    }

    fn get_mint(&self) -> Option<&str> {
        self.mint.as_deref()
    }

    fn get_price(&self) -> Option<f64> {
        self.price
    }

    fn get_timestamp(&self) -> Option<DateTime<Utc>> {
        self.timestamp
    }

    fn get_slot(&self) -> Option<u64> {
        self.slot
    }

    fn as_notifiable(&self) -> Option<Box<dyn Notifiable + Send + Sync>> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_creator(&self) -> Option<solana_sdk::pubkey::Pubkey> {
        None
    }
}

#[tokio::test]
async fn test_initial_position_creation() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry,
    );

    // Test initial position creation
    let event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };

    let result = manager.handle_execution(&event).await?;
    match result {
        PositionEvent::PositionCreated(position) => {
            assert_eq!(position.mint, "TESTMINT");
            assert_eq!(position.amount, 100.0);
            assert_eq!(position.entry_price, Some(1.0));
            assert_eq!(position.current_price, Some(1.0));
            assert_eq!(position.pnl_pct, Some(0.0));
        }
        PositionEvent::PositionUpdated(_) => panic!("Unexpected PositionUpdated event"),
        PositionEvent::PositionClosed { .. } => panic!("Unexpected PositionClosed event"),
    }

    Ok(())
}

#[tokio::test]
async fn test_try_mark_pending_sell() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Should successfully mark a new position as pending sell
    let result = manager.try_mark_pending_sell("TESTMINT").await;
    assert!(result, "Expected to successfully mark as pending sell");
    assert!(
        manager.is_pending_sell("TESTMINT"),
        "Position should be marked as pending sell"
    );

    // Should fail to mark the same position again
    let result = manager.try_mark_pending_sell("TESTMINT").await;
    assert!(
        !result,
        "Expected to fail when marking the same position again"
    );

    // Should successfully mark a different position
    let result = manager.try_mark_pending_sell("ANOTHERMINT").await;
    assert!(result, "Expected to successfully mark different position");
    assert!(
        manager.is_pending_sell("ANOTHERMINT"),
        "Position should be marked as pending sell"
    );

    Ok(())
}

#[tokio::test]
async fn test_position_average_price_calculation() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // First buy
    let event1 = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&event1).await?;

    // Second buy at different price
    let event2 = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 200.0,
        quote_amount_change: None,
        price: Some(2.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };

    let result = manager.handle_execution(&event2).await?;
    match result {
        PositionEvent::PositionUpdated(position) => {
            assert_eq!(position.mint, "TESTMINT");
            assert_eq!(position.amount, 300.0);
            assert_eq!(position.entry_price, Some(1.6666666666666667)); // (100*1 + 200*2)/300
            assert_eq!(position.current_price, Some(2.0));
            // Use approx_eq! for floating point comparison with epsilon
            assert!(approx_eq!(
                f64,
                position.pnl_pct.unwrap(),
                20.0,
                epsilon = 0.0001
            ));
        }
        PositionEvent::PositionCreated(_) => panic!("Unexpected PositionCreated event"),
        PositionEvent::PositionClosed { .. } => panic!("Unexpected PositionClosed event"),
    }

    Ok(())
}

#[tokio::test]
async fn test_position_price_update() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Create initial position
    let event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&event).await?;

    // Update price
    let update_result = manager.update_price("TESTMINT", 1.5, Utc::now()).await?;
    match update_result {
        PositionEvent::PositionUpdated(position) => {
            assert_eq!(position.mint, "TESTMINT");
            assert_eq!(position.amount, 100.0);
            assert_eq!(position.entry_price, Some(1.0));
            assert_eq!(position.current_price, Some(1.5));
            assert_eq!(position.pnl_pct, Some(50.0)); // ((1.5 - 1.0)/1.0)*100
        }
        PositionEvent::PositionCreated(_) => panic!("Unexpected PositionCreated event"),
        PositionEvent::PositionClosed { .. } => panic!("Unexpected PositionClosed event"),
    }

    Ok(())
}

#[tokio::test]
async fn test_position_sell_reduces_amount() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Initial buy
    let buy_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&buy_event).await?;

    // Sell half
    let sell_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: -50.0,
        quote_amount_change: None,
        price: Some(1.5),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };

    let result = manager.handle_execution(&sell_event).await?;
    match result {
        PositionEvent::PositionUpdated(position) => {
            assert_eq!(position.mint, "TESTMINT");
            assert_eq!(position.amount, 50.0);
            assert_eq!(position.entry_price, Some(1.0)); // Entry price shouldn't change
            assert_eq!(position.current_price, Some(1.5));
            assert_eq!(position.pnl_pct, Some(50.0)); // ((1.5 - 1.0)/1.0)*100
        }
        PositionEvent::PositionCreated(_) => panic!("Unexpected PositionCreated event"),
        PositionEvent::PositionClosed { .. } => panic!("Unexpected PositionClosed event"),
    }

    Ok(())
}

#[tokio::test]
async fn test_position_closing() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Initial buy
    let buy_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&buy_event).await?;

    // Sell all
    let sell_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: -100.0,
        quote_amount_change: None,
        price: Some(1.5),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: true,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };

    let result = manager.handle_execution(&sell_event).await?;
    match result {
        PositionEvent::PositionClosed {
            position,
            realized_pnl_sol,
            pnl_pct,
            ..
        } => {
            assert_eq!(position.mint, "TESTMINT");
            assert_eq!(realized_pnl_sol, Some(50.0));
            assert_eq!(pnl_pct, Some(50.0));
        }
        PositionEvent::PositionCreated(_) => panic!("Unexpected PositionCreated event"),
        PositionEvent::PositionUpdated(_) => panic!("Unexpected PositionUpdated event"),
    }

    // Verify position is removed
    assert!(manager.get_position("TESTMINT").await.is_none());

    Ok(())
}

#[tokio::test]
async fn test_timer_handling_with_various_ages() -> Result<()> {
    let _guard = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter(EnvFilter::from_default_env())
        .try_init();

    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );
    let now = Utc::now();

    // Create position with entry time 23 hours ago
    let event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: now - chrono::Duration::hours(23),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&event).await?;

    // Timer event at 23.5 hours - should not trigger sell
    let timer_event = TimerEvent {
        timestamp: now + chrono::Duration::minutes(30),
    };
    debug!("Testing timer event at 23.5 hours (before max holding period)");
    let position = manager.get_position("TESTMINT").await.unwrap();
    debug!(
        "Position age: {:?}",
        timer_event
            .timestamp
            .signed_duration_since(position.entry_time)
    );
    debug!("Max holding period: {:?}", manager.get_max_holding_period());
    let orders = manager.handle_timer(&timer_event).await?;
    debug!("Orders generated: {:?}", orders);
    assert!(
        orders.is_empty(),
        "Expected no orders but got {} orders",
        orders.len()
    );

    // Timer event at 24.5 hours after position creation - should trigger sell
    let timer_event = TimerEvent {
        timestamp: now + chrono::Duration::minutes(90),
    };
    debug!("Testing timer event at 24.5 hours (after max holding period)");
    let position = manager.get_position("TESTMINT").await.unwrap();
    debug!(
        "Position age: {:?}",
        timer_event
            .timestamp
            .signed_duration_since(position.entry_time)
    );
    debug!("Max holding period: {:?}", manager.get_max_holding_period());
    debug!(
        "Pending sells before timer: {:?}",
        manager.get_pending_sells()
    );
    let orders = manager.handle_timer(&timer_event).await?;
    debug!("Orders generated: {:?}", orders);
    debug!(
        "Pending sells after timer: {:?}",
        manager.get_pending_sells()
    );
    assert_eq!(
        orders.len(),
        1,
        "Expected 1 order but got {} orders",
        orders.len()
    );
    assert_eq!(orders[0].mint, "TESTMINT");
    match &orders[0].order_type {
        OrderType::Sell {
            token_amount,
            clear_position: _,
        } => assert_eq!(*token_amount, 100.0),
        _ => panic!("Expected sell order"),
    }

    Ok(())
}

#[tokio::test]
async fn test_duplicate_timer_event_handling() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );
    let now = Utc::now();

    // Create position with entry time 25 hours ago
    let event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: now - chrono::Duration::hours(25),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&event).await?;

    // First timer event - should trigger sell
    let timer_event = TimerEvent { timestamp: now };
    let orders = manager.handle_timer(&timer_event).await?;
    assert_eq!(orders.len(), 1);

    // Manually mark as pending sell as the position_handler would do
    manager.try_mark_pending_sell("TESTMINT").await;

    // Second timer event - should not trigger another sell
    let orders = manager.handle_timer(&timer_event).await?;
    assert!(orders.is_empty());

    Ok(())
}

#[tokio::test]
async fn test_pending_sell_tracking() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );
    let now = Utc::now();

    // Create position with entry time 25 hours ago
    let execution_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: 100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: now - chrono::Duration::hours(25),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&execution_event).await?;

    // Timer event - should trigger sell and mark as pending
    let timer_event = TimerEvent { timestamp: now };
    let orders = manager.handle_timer(&timer_event).await?;
    assert_eq!(orders.len(), 1);

    // Manually mark as pending sell as the position_handler would do
    manager.try_mark_pending_sell("TESTMINT").await;
    assert!(manager.is_pending_sell("TESTMINT"));

    // Simulate order completion
    let fill_event = ExecutionEvent::OrderFilled {
        mint: "TESTMINT".to_string(),
        token_amount_change: -100.0,
        quote_amount_change: None,
        price: Some(1.0),
        timestamp: now,
        slippage: None,
        clear_position: true,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    debug!(
        "Before handling execution - pending sells: {:?}",
        manager.get_pending_sells()
    );
    debug!(
        "Current position: {:?}",
        manager.get_position("TESTMINT").await
    );
    let result = manager.handle_execution(&fill_event).await?;
    debug!(
        "After handling execution - pending sells: {:?}",
        manager.get_pending_sells()
    );
    debug!("Execution result: {:?}", result);
    debug!(
        "Updated position: {:?}",
        manager.get_position("TESTMINT").await
    );

    // Verify pending sell is cleared
    assert!(
        !manager.is_pending_sell("TESTMINT"),
        "Pending sell flag not cleared for TESTMINT. Current pending sells: {:?}",
        manager.get_pending_sells()
    );

    Ok(())
}

#[tokio::test]
async fn test_reject_signal_when_max_positions_reached() -> Result<()> {
    let registry = Registry::new();
    let max_positions = 1;
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24),
        max_positions,
        &registry,
    );

    // Create first position
    let signal1 = MockSignal {
        mint: Some("MINT1".to_string()),
        price: Some(1.0),
        timestamp: Some(Utc::now()),
        slot: Some(1000),
    };

    let order1_result = manager.handle_signal(&signal1).await;
    assert!(order1_result.is_ok());
    assert!(order1_result.as_ref().unwrap().is_some());

    let fill_event1 = ExecutionEvent::OrderFilled {
        mint: "MINT1".to_string(),
        token_amount_change: 1.0,
        quote_amount_change: Some(-0.1),
        price: Some(1.0),
        timestamp: Utc::now(),
        slippage: None,
        clear_position: false,
        force_position_clear: false,
        execution_latency_in_slots: None,
        signal_id: None,
        confirmed_slot: Some(0),
        confirmed_signature: Some(Signature::default()),
    };
    manager.handle_execution(&fill_event1).await?;

    assert_eq!(manager.get_open_position_count().await, max_positions);
    assert!(manager.get_position("MINT1").await.is_some());

    // Attempt to create second position
    let signal2 = MockSignal {
        mint: Some("MINT2".to_string()),
        price: Some(2.0),
        timestamp: Some(Utc::now()),
        slot: Some(1001),
    };

    let order2_result = manager.handle_signal(&signal2).await;
    assert!(order2_result.is_err());

    match order2_result {
        Err(PositionError::MaxOpenPositionsReached(limit)) => {
            assert_eq!(limit, max_positions);
        }
        _ => panic!("Expected MaxOpenPositionsReached error"),
    }

    assert_eq!(manager.get_open_position_count().await, max_positions);
    assert!(manager.get_position("MINT2").await.is_none());

    Ok(())
}

#[tokio::test]
async fn test_rejected_order_does_not_update_position() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Rejected order
    let event = ExecutionEvent::OrderRejected {
        mint: "TESTMINT".to_string(),
        reason: "test".to_string(),
    };

    let result = manager.handle_execution(&event).await;
    assert!(result.is_err());

    // Verify no position was created
    assert!(manager.get_position("TESTMINT").await.is_none());

    Ok(())
}

#[tokio::test]
async fn test_add_orphan_position() -> Result<()> {
    let registry = Registry::new();
    let manager = InMemoryPositionManager::new(
        0.1,
        10.0,
        chrono::Duration::hours(24), // 24 hour max holding period
        10,                          // max_open_positions
        &registry.clone(),
    );

    // Add orphan position
    let mint = "ORPHANMINT".to_string();
    let amount = 100u64;
    manager.add_orphan_position(mint.clone(), amount).await?;

    // Verify position was created
    let position = manager.get_position(&mint).await;
    assert!(position.is_some());

    let position = position.unwrap();
    assert_eq!(position.mint, mint);
    assert_eq!(position.amount, amount as f64);
    assert_eq!(position.entry_price, None); // Orphan positions have no entry price
    assert_eq!(position.current_price, None); // Orphan positions have no current price
    assert_eq!(position.pnl_pct, None); // Orphan positions have no PnL
    assert_eq!(position.entry_slot, 0); // Orphan positions have entry slot 0
    assert_eq!(position.sell_failure_count, 0);

    // Verify mint is marked as bought to prevent repeat buys
    assert!(!manager.try_mark_for_buying(&mint).await);

    Ok(())
}
