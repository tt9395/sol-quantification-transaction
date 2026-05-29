#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use trading_types::{
        BaseTradeEvent, PumpFunTradeEvent, TokenCreationEvent, TokenEvent, TokenTradeEvent,
        TradeEventType,
    };

    use crate::{
        domain::SystemEvent,
        event_coordinator::{event_coordinator::EventCoordinator, BacktestEventCoordinator},
        repo::{MockTokenCreationRepo, MockTokenTradeRepo},
    };

    #[tokio::test]
    async fn test_init_with_events() {
        let now = Utc::now();
        let creation_event = TokenCreationEvent {
            tx_type: TradeEventType::Create,
            signature: "test_signature".to_string(),
            timestamp: now,
            mint: "test_mint".to_string(),
            symbol: "TEST".to_string(),
            trader_public_key: "trader_key".to_string(),
            bonding_curve_key: "curve_key".to_string(),
            initial_buy: 100.0,
            v_tokens_in_bonding_curve: 1000.0,
            v_sol_in_bonding_curve: 500.0,
            market_cap_sol: 1000.0,
            name: "Test Token".to_string(),
            uri: "https://example.com/token".to_string(),
            dex: trading_types::Dex::PumpFun,
        };

        let trade_event = PumpFunTradeEvent {
            base: BaseTradeEvent {
                signature: "signature".to_string(),
                timestamp: now + Duration::minutes(1),
                trader_public_key: "trader_key".to_string(),
                tx_type: TradeEventType::Buy,
                dex: trading_types::Dex::PumpFun,
                slot: 0,
            },
            mint: "test_mint".to_string(),
            market_cap_sol: Some(1000.0),
            token_amount: 10.0,
            new_token_balance: Some(20.0),
            bonding_curve_key: Some("curve_key".to_string()),
            v_tokens_in_bonding_curve: Some(1010.0),
            v_sol_in_bonding_curve: Some(550.0),
        };

        let creation_repo = MockTokenCreationRepo::new(vec![creation_event.clone()]);
        let trade_repo = MockTokenTradeRepo::new(vec![trade_event.clone().into()]);

        let coordinator = BacktestEventCoordinator::new(
            Duration::minutes(5),
            Some(now),
            Some(now + Duration::hours(1)),
        );

        let result = coordinator.init(&creation_repo, &trade_repo).await;
        assert!(result.is_ok(), "Initialization should succeed");
    }

    #[tokio::test]
    async fn test_next_event_sequence() {
        let now = Utc::now();
        let creation_event = TokenCreationEvent {
            tx_type: TradeEventType::Create,
            signature: "test_signature".to_string(),
            timestamp: now,
            mint: "test_mint".to_string(),
            symbol: "TEST".to_string(),
            trader_public_key: "trader_key".to_string(),
            bonding_curve_key: "curve_key".to_string(),
            initial_buy: 100.0,
            v_tokens_in_bonding_curve: 1000.0,
            v_sol_in_bonding_curve: 500.0,
            market_cap_sol: 1000.0,
            name: "Test Token".to_string(),
            uri: "https://example.com/token".to_string(),
            dex: trading_types::Dex::PumpFun,
        };

        let trade_event = PumpFunTradeEvent {
            base: BaseTradeEvent {
                signature: "signature".to_string(),
                timestamp: now + Duration::minutes(1),
                trader_public_key: "trader_key".to_string(),
                tx_type: TradeEventType::Buy,
                dex: trading_types::Dex::PumpFun,
                slot: 0,
            },
            market_cap_sol: Some(1000.0),
            mint: "test_mint".to_string(),
            token_amount: 10.0,
            new_token_balance: Some(20.0),
            bonding_curve_key: Some("curve_key".to_string()),
            v_tokens_in_bonding_curve: Some(1010.0),
            v_sol_in_bonding_curve: Some(550.0),
        };

        let creation_repo = MockTokenCreationRepo::new(vec![creation_event.clone()]);
        let trade_repo = MockTokenTradeRepo::new(vec![trade_event.clone().into()]);

        let coordinator = BacktestEventCoordinator::new(
            Duration::minutes(5),
            Some(now),
            Some(now + Duration::hours(1)),
        );
        coordinator.init(&creation_repo, &trade_repo).await.unwrap();

        // First event should be a timer event
        let first_event = coordinator.next_event().await.unwrap();
        match first_event {
            SystemEvent::Timer(timer_event) => {
                assert_eq!(timer_event.timestamp, now);
            }
            _ => panic!("Expected timer event first"),
        }

        // Next event should be the creation event
        let second_event = coordinator.next_event().await.unwrap();
        match second_event {
            SystemEvent::Token(TokenEvent::Create(evt)) => {
                assert_eq!(evt.mint, "test_mint");
            }
            _ => panic!("Expected creation event"),
        }

        // Next event should be the trade event
        let third_event = coordinator.next_event().await.unwrap();
        match third_event {
            SystemEvent::Token(TokenEvent::Buy(evt)) => {
                assert_eq!(evt.pumpFun().unwrap().mint, "test_mint");
            }
            _ => panic!("Expected buy event"),
        }
    }

    #[tokio::test]
    async fn test_enqueue_custom_event() {
        let now = Utc::now();
        let coordinator = BacktestEventCoordinator::new(
            Duration::minutes(5),
            Some(now),
            Some(now + Duration::hours(1)),
        );

        // Create a dummy custom event
        let custom_event = SystemEvent::Token(TokenEvent::Create(TokenCreationEvent {
            tx_type: TradeEventType::Create,
            signature: "custom_signature".to_string(),
            timestamp: now,
            mint: "custom_mint".to_string(),
            symbol: "CUST".to_string(),
            trader_public_key: "custom_trader".to_string(),
            bonding_curve_key: "custom_curve".to_string(),
            initial_buy: 50.0,
            v_tokens_in_bonding_curve: 500.0,
            v_sol_in_bonding_curve: 250.0,
            market_cap_sol: 500.0,
            name: "Custom Token".to_string(),
            uri: "https://example.com/custom".to_string(),
            dex: trading_types::Dex::PumpFun,
        }));

        // Enqueue the custom event
        coordinator
            .enqueue_event(custom_event.clone())
            .await
            .unwrap();

        // Retrieve the enqueued event
        let retrieved_event = coordinator.next_event().await.unwrap();
        assert_eq!(retrieved_event, custom_event);
    }
}
