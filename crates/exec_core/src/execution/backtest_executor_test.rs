use chrono::Utc;
use trading_types::{PumpFunTradeEvent, TradeEventType};

use super::*;

#[tokio::test]
async fn test_price_tracking() {
    let executor = BacktestOrderExecutor::new(0.01, 0.01);

    // Create test trade events
    let trade1 = PumpFunTradeEvent::new(
        "sig1".to_string(),
        "TOKEN1".to_string(),
        "trader1".to_string(),
        TradeEventType::Buy,
        100.0,      // token_amount
        Some(1.74), // sol_amount
        Some(1000.0),
        Some(100.0),
        Some(100.0),
        None, // real_sol_reserves
        None, // real_token_reserves
        None, // fee_recipient
        None, // fee_basis_points
        None, // fee_amount
        None, // creator
        None, // creator_fee_basis_points
        None, // creator_fee_amount
        Utc::now(),
        0,
    );

    let trade2 = PumpFunTradeEvent::new(
        "sig2".to_string(),
        "TOKEN2".to_string(),
        "trader2".to_string(),
        TradeEventType::Buy,
        50.0,
        Some(0.13), // sol_amount
        Some(500.0),
        Some(50.0),
        Some(50.0),
        None, // real_sol_reserves
        None, // real_token_reserves
        None, // fee_recipient
        None, // fee_basis_points
        None, // fee_amount
        None, // creator
        None, // creator_fee_basis_points
        None, // creator_fee_amount
        Utc::now(),
        0,
    );

    // Handle trades to update prices
    executor.handle_token_trade(&trade1.into()).await.unwrap();
    executor.handle_token_trade(&trade2.into()).await.unwrap();

    // Verify prices are tracked correctly
    assert_eq!(executor.last_prices("TOKEN1").await, Some(0.1));
    assert_eq!(executor.last_prices("TOKEN2").await, Some(0.1));
}

#[tokio::test]
async fn test_slippage_calculation() {
    let executor = BacktestOrderExecutor::new(0.01, 0.01); // 1% slippage

    // Setup initial price
    let trade = PumpFunTradeEvent::new(
        "sig1".to_string(),
        "TOKEN1".to_string(),
        "trader1".to_string(),
        TradeEventType::Buy,
        100.0,     // token_amount
        Some(1.0), // sol_amount
        Some(1000.0),
        Some(100.0),
        Some(100.0),
        None, // real_sol_reserves
        None, // real_token_reserves
        None, // fee_recipient
        None, // fee_basis_points
        None, // fee_amount
        None, // creator
        None, // creator_fee_basis_points
        None, // creator_fee_amount
        Utc::now(),
        0,
    );
    executor.handle_token_trade(&trade.into()).await.unwrap();

    // Test buy order with slippage
    let buy_order = Order {
        mint: "TOKEN1".to_string(),
        order_type: OrderType::Buy { sol_amount: 1.0 }, // 1 SOL buy
        price: Some(0.1),
        status: OrderStatus::Pending,
        timestamp: Utc::now(),
        signal_slot: None,
        signal_id: None,
    };

    let result = executor.execute_market_order(buy_order).await.unwrap();
    if let ExecutionEvent::OrderFilled { price, .. } = result {
        assert_eq!(price, Some(0.101)); // 0.1 * 1.01
    } else {
        panic!("Expected OrderFilled event");
    }

    // Test sell order with slippage
    let sell_order = Order {
        mint: "TOKEN1".to_string(),
        order_type: OrderType::Sell {
            token_amount: 10.0,
            clear_position: false,
        }, // Sell 10 tokens
        price: Some(0.1),
        status: OrderStatus::Pending,
        timestamp: Utc::now(),
        signal_slot: None,
        signal_id: None,
    };

    let result = executor.execute_market_order(sell_order).await.unwrap();
    if let ExecutionEvent::OrderFilled { price, .. } = result {
        assert_eq!(price, Some(0.099)); // 0.1 * 0.99
    } else {
        panic!("Expected OrderFilled event");
    }
}

#[tokio::test]
async fn test_missing_price_data() {
    let executor = BacktestOrderExecutor::new(0.01, 0.01);

    let order = Order {
        mint: "UNKNOWN".to_string(),
        order_type: OrderType::Buy { sol_amount: 1.0 }, // 1 SOL buy
        price: Some(0.1),
        status: OrderStatus::Pending,
        timestamp: Utc::now(),
        signal_slot: None,
        signal_id: None,
    };

    let result = executor.execute_market_order(order).await;
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().to_string(), "No price data for UNKNOWN");
}
