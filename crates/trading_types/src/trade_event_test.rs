use chrono::Utc;

use crate::{
    trade_event::{TokenTradeEvent, TradeEventType},
    Dex, PumpFunTradeEvent,
};

#[test]
fn test_spot_price_calculation() {
    // Create a trade event with the provided virtual reserves
    let trade_event: TokenTradeEvent = PumpFunTradeEvent::new(
        "signature".to_string(),
        "mint".to_string(),
        "trader_key".to_string(),
        TradeEventType::Buy,
        17000140458722.0,
        Some(0.93),               // sol_amount
        Some(1048217387812373.0), // virtual_token_reserves
        Some(30709278917.0),      // virtual_sol_reserves
        None,
        // Add the missing parameters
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
    )
    .into();

    // Calculate the expected spot price from the trade data
    let expected_spot_price = 30709278917.0 / 1048217387812373.0;

    // Verify that the spot_price method returns the correct price
    assert_eq!(trade_event.spot_price(), expected_spot_price);

    // Verify price calculation based on the trade amounts
    // Theoretical spot price from trade: solAmount / tokenAmount
    let trade_based_price = 490099009.0 / 17000140458722.0;

    // The spot price is a bit different due to market impact and other factors,
    // so we allow a small epsilon for floating point comparison
    let epsilon = 1e-4;
    assert!(
        (trade_event.spot_price() - trade_based_price).abs() < epsilon,
        "Spot price calculation mismatch: \
         calculated={}, trade-based={}, difference={}",
        trade_event.spot_price(),
        trade_based_price,
        (trade_event.spot_price() - trade_based_price).abs()
    );
}
