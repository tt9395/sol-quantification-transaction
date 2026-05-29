use std::{collections::HashSet, sync::Arc};

use chrono::Utc;
use prometheus::Registry;
use solana_sdk::signature::Signature;
use trade_server::{
    domain::SystemEvent,
    position::{Position, PositionEvent},
    signal::{SignalGenerator, TradableSignal},
};
use trading_types::{BaseTradeEvent, PumpFunTradeEvent, TokenTradeEvent, TradeEventType};

use crate::{sig_gen::SniperSignalGenerator, signal::SniperSignal, wallet_service::WalletService};

#[tokio::test]
async fn test_generate_signal_from_watched_wallet() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None, // No SOL amount threshold
        None, // No max market cap threshold
        None, // No min market cap threshold
    )
    .unwrap();

    // Create a token buy event from a watched wallet
    let trade_event = create_test_trade_event(
        "smart_money_wallet123",
        "test_mint",
        100.0,
        0.05,
        TradeEventType::Buy,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(trade_event.clone()));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify signal is generated and contains correct data
    assert_eq!(signals.len(), 1, "Should generate exactly one signal");

    if let Some(signal) = signals.first() {
        // Downcast the trait object to the concrete SniperSignal type
        if let Some(sniper_signal) = signal.as_any().downcast_ref::<SniperSignal>() {
            assert_eq!(sniper_signal.wallet_address, "smart_money_wallet123");
            assert_eq!(sniper_signal.mint, "test_mint");
            assert_eq!(sniper_signal.price, 0.05); // Ensure this reflects the expected price calculation
            assert!(sniper_signal.pass_filter);
        }
    }
}

#[tokio::test]
async fn test_no_signal_from_unwatched_wallet() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None, // No SOL amount threshold
        None, // No max market cap threshold
        None, // No min market cap threshold
    )
    .unwrap();

    // Create a token buy event from an unwatched wallet
    let trade_event = create_test_trade_event(
        "regular_wallet456",
        "test_mint",
        100.0,
        0.05,
        TradeEventType::Buy,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(trade_event.clone()));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify no signal is generated
    assert_eq!(
        signals.len(),
        0,
        "Should not generate any signals for unwatched wallet"
    );
}

#[tokio::test]
async fn test_wallet_performance_tracking() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None, // No SOL amount threshold
        None, // No max market cap threshold
        None, // No min market cap threshold
    )
    .unwrap();

    // Create and process a buy signal
    let trade_event = create_test_trade_event(
        "smart_money_wallet123",
        "test_mint",
        100.0,
        0.05,
        TradeEventType::Buy,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(trade_event.clone()));
    let signals = sig_gen.generate_signal(&system_event).await.unwrap();
    let signal_id = signals[0].signal_id().to_string();

    // Simulate position closing with profit
    let close_event = SystemEvent::Position(PositionEvent::PositionClosed {
        position: Position {
            mint: "test_mint".to_string(),
            amount: 100.0,
            entry_price: Some(0.05),
            current_price: Some(0.1),
            current_price_updated_time: Utc::now(),
            pnl_pct: Some(100.0),
            entry_time: Utc::now(),
            signal_id: Some(signal_id.clone()),
            entry_signature: Signature::default(),
            entry_slot: 0,
            sell_failure_count: 0,
        },
        realized_pnl_sol: Some(5.0),
        pnl_pct: Some(100.0),
        holding_period: chrono::Duration::seconds(60),
        signal_id: Some(signal_id),
    });
    sig_gen.generate_signal(&close_event).await.unwrap();

    // Verify wallet performance was updated
    let performance = sig_gen
        .get_wallet_performance("smart_money_wallet123")
        .expect("Wallet performance should exist");
    assert_eq!(performance.total_trades, 1);
    assert_eq!(performance.winning_trades, 1);
    assert_eq!(performance.win_rate(), 100.0);
    assert_eq!(performance.current_consecutive_losses, 0);
}

#[tokio::test]
async fn test_no_signal_for_sell_event() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None, // No SOL amount threshold
        None, // No max market cap threshold
        None, // No min market cap threshold
    )
    .unwrap();

    // Create a token sell event from a watched wallet
    let trade_event = create_test_trade_event(
        "smart_money_wallet123",
        "test_mint",
        100.0,
        0.05,
        TradeEventType::Sell,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Sell(trade_event.clone()));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify no signal is generated for sell events
    assert_eq!(
        signals.len(),
        0,
        "Should not generate signals for sell events, even from watched wallets"
    );
}

#[tokio::test]
async fn test_filter_large_buy_orders() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());

    // Create signal generator with max SOL amount threshold of 8.0
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        Some(8.0), // Set max_wallet_buy_sol_amount to 8.0 SOL
        None,      // No max market cap threshold
        None,      // No min market cap threshold
    )
    .unwrap();

    // Create a token buy event from a watched wallet with large SOL amount
    // 200 * 1e9 tokens * 0.05 SOL = 10.0 SOL (exceeds 8.0 threshold)
    let trade_event = create_test_trade_event(
        "smart_money_wallet123",
        "test_mint",
        200_000_000_000.0, // token_amount
        0.05, // price (SOL per token), this is for annonation only, the price is calculated from the bonding curve
        TradeEventType::Buy,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(trade_event.clone()));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify no signal is generated due to exceeding SOL amount threshold
    assert_eq!(
        signals.len(),
        0,
        "Should not generate signals for buy orders exceeding SOL amount threshold"
    );
}

#[tokio::test]
async fn test_allow_small_buy_orders() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());

    // Create signal generator with max SOL amount threshold of 7.0
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        Some(7.0), // Set max_wallet_buy_sol_amount to 7.0 SOL
        None,      // No max market cap threshold
        None,      // No min market cap threshold
    )
    .unwrap();

    // Create a token buy event from a watched wallet with small SOL amount
    // 100 * 1e9 tokens * 0.05 SOL = 5.0 SOL (below 7.0 threshold)
    let trade_event = create_test_trade_event(
        "smart_money_wallet123",
        "test_mint",
        100_000_000_000.0, // token_amount
        0.05, // price (SOL per token), this is for annonation only, the price is calculated from the bonding curve
        TradeEventType::Buy,
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(trade_event.clone()));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify signal is generated since SOL amount is below threshold
    assert_eq!(
        signals.len(),
        1,
        "Should generate signals for buy orders below SOL amount threshold"
    );
}

#[tokio::test]
async fn test_filter_large_market_cap() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());

    // Create signal generator with max market cap threshold of 100.0 SOL
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None,        // No SOL amount threshold
        Some(100.0), // Set max_market_cap_threshold to 100.0 SOL
        None,        // No min market cap threshold
    )
    .unwrap();

    // Create a token buy event from a watched wallet with large market cap (200 SOL)
    let large_cap_event = create_test_trade_event_with_market_cap(
        "smart_money_wallet123",
        "large_cap_token",
        100.0, // token_amount
        0.05,  // price
        TradeEventType::Buy,
        200.0,                   // market_cap_sol (exceeds 100.0 threshold)
        200.0 * 1_000_000_000.0, // v_sol_in_bonding_curve (virtual SOL in lamports)
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(large_cap_event));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify no signal is generated due to exceeding market cap threshold
    assert_eq!(
        signals.len(),
        0,
        "Should not generate signals for tokens with market cap exceeding threshold"
    );

    // Create a token buy event from a watched wallet with small market cap (50 SOL)
    let small_cap_event = create_test_trade_event_with_market_cap(
        "smart_money_wallet123",
        "small_cap_token",
        100.0, // token_amount
        0.05,  // price
        TradeEventType::Buy,
        50.0,                   // market_cap_sol (below 100.0 threshold)
        50.0 * 1_000_000_000.0, // v_sol_in_bonding_curve (virtual SOL in lamports)
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(small_cap_event));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify signal is generated since market cap is below threshold
    assert_eq!(
        signals.len(),
        1,
        "Should generate signals for tokens with market cap below threshold"
    );
}

#[tokio::test]
async fn test_filter_small_market_cap() {
    // Setup wallet service with watched wallet
    let registry = Registry::new();
    let wallet_service = Arc::new(
        WalletService::new(
            None,
            HashSet::from(["smart_money_wallet123".to_string()]),
            &registry,
        )
        .unwrap(),
    );
    // Create a new registry for signal generator to avoid metric registration conflicts
    let sig_registry = Registry::new();
    let blacklist_service = Arc::new(crate::blacklist_service::InMemoryBlacklistService::new());

    // Create signal generator with min market cap threshold of 50.0 SOL
    let mut sig_gen = SniperSignalGenerator::new(
        wallet_service,
        blacklist_service,
        &sig_registry,
        None,       // No SOL amount threshold
        None,       // No max market cap threshold
        Some(50.0), // Set min_market_cap_threshold to 50.0 SOL
    )
    .unwrap();

    // Create a token buy event from a watched wallet with small market cap (25 SOL)
    let small_cap_event = create_test_trade_event_with_market_cap(
        "smart_money_wallet123",
        "small_cap_token",
        100.0, // token_amount
        0.05,  // price
        TradeEventType::Buy,
        25.0,                   // market_cap_sol (below 50.0 threshold)
        25.0 * 1_000_000_000.0, // v_sol_in_bonding_curve (virtual SOL in lamports)
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(small_cap_event));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify no signal is generated due to market cap below threshold
    assert_eq!(
        signals.len(),
        0,
        "Should not generate signals for tokens with market cap below threshold"
    );

    // Create a token buy event from a watched wallet with sufficient market cap (75 SOL)
    let sufficient_cap_event = create_test_trade_event_with_market_cap(
        "smart_money_wallet123",
        "sufficient_cap_token",
        100.0, // token_amount
        0.05,  // price
        TradeEventType::Buy,
        75.0,                   // market_cap_sol (above 50.0 threshold)
        75.0 * 1_000_000_000.0, // v_sol_in_bonding_curve (virtual SOL in lamports)
    );
    let system_event = SystemEvent::Token(trading_types::TokenEvent::Buy(sufficient_cap_event));

    // Generate signals
    let signals: Vec<Box<dyn TradableSignal>> =
        sig_gen.generate_signal(&system_event).await.unwrap();

    // Verify signal is generated since market cap is above threshold
    assert_eq!(
        signals.len(),
        1,
        "Should generate signals for tokens with market cap above threshold"
    );
}

// Helper function to create test trade events with specific market cap
fn create_test_trade_event_with_market_cap(
    trader: &str,
    mint: &str,
    amount: f64,
    _price: f64,
    tx_type: TradeEventType,
    market_cap_sol: f64,
    v_sol_in_bonding_curve: f64,
) -> TokenTradeEvent {
    PumpFunTradeEvent {
        base: BaseTradeEvent {
            signature: "test_signature".to_string(),
            trader_public_key: trader.to_string(),
            dex: trading_types::Dex::PumpFun,
            slot: 0,
            tx_type,
            timestamp: Utc::now(),
        },
        mint: mint.to_string(),
        token_amount: amount,
        sol_amount: Some(amount * 0.05), // Example conversion rate
        new_token_balance: Some(100.0),
        bonding_curve_key: Some("curve_key".to_string()),
        v_tokens_in_bonding_curve: Some(1000.0),
        v_sol_in_bonding_curve: Some(v_sol_in_bonding_curve),
        market_cap_sol: Some(market_cap_sol * 1_000_000_000.0), // Convert SOL to lamports
        real_sol_reserves: None,
        real_token_reserves: None,
        fee_recipient: None,
        fee_basis_points: None,
        fee_amount: None,
        creator: None,
        creator_fee_basis_points: None,
        creator_fee_amount: None,
    }
    .into()
}

fn create_test_trade_event(
    trader: &str,
    mint: &str,
    amount: f64,
    _price: f64,
    tx_type: TradeEventType,
) -> TokenTradeEvent {
    PumpFunTradeEvent {
        base: BaseTradeEvent {
            signature: "test_signature".to_string(),
            trader_public_key: trader.to_string(),
            dex: trading_types::Dex::PumpFun,
            slot: 0,
            tx_type,
            timestamp: Utc::now(),
        },
        mint: mint.to_string(),
        token_amount: amount,
        sol_amount: Some(amount * 0.05), // Example conversion rate
        new_token_balance: Some(100.0),
        bonding_curve_key: Some("curve_key".to_string()),
        v_tokens_in_bonding_curve: Some(1000.0),
        v_sol_in_bonding_curve: Some(50.0),
        market_cap_sol: Some(50.0),
        real_sol_reserves: None,
        real_token_reserves: None,
        fee_recipient: None,
        fee_basis_points: None,
        fee_amount: None,
        creator: None,
        creator_fee_basis_points: None,
        creator_fee_amount: None,
    }
    .into()
}
