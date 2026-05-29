use futures::pin_mut;
use futures_channel::mpsc::{UnboundedSender, unbounded};
use futures_util::{StreamExt, TryStreamExt, future};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Utf8Bytes;
use trading_types::{KLineEvent, KLineInterval, TokenEvent, TokenTradeEvent};

use crate::app::RedisConfig;
use crate::subscription_types::{ClientSubscription, SubscriptionMessage};

type Tx = UnboundedSender<tokio_tungstenite::tungstenite::Message>;
type PeerMap = Arc<Mutex<HashMap<SocketAddr, (Tx, ClientSubscription)>>>;

#[derive(Clone)]
struct ConnectionConfig {
    enable_special_subscriptions: bool,
}

pub struct SubnMux {
    pub ws_listen_addr: String,
    pub redis_config: RedisConfig,
    pub base_path: Option<String>,
    pub enable_special_subscriptions: bool,
}

impl SubnMux {
    pub fn new(listen_addr: String, redis_config: RedisConfig) -> Self {
        SubnMux {
            ws_listen_addr: listen_addr,
            redis_config,
            base_path: None,
            enable_special_subscriptions: false,
        }
    }

    pub fn with_base_path(mut self, base_path: Option<String>) -> Self {
        self.base_path = base_path;
        self
    }

    pub fn with_special_subscriptions(mut self, enable: bool) -> Self {
        self.enable_special_subscriptions = enable;
        self
    }

    pub async fn reset(&mut self) -> anyhow::Result<()> {
        // Reset logic for the WebSocket subscription, if needed
        tracing::info!(
            "Resetting WebSocket subscriptions for URI: {}",
            self.ws_listen_addr
        );
        Ok(())
    }

    async fn handle_connection(
        peer_map: PeerMap,
        stream: TcpStream,
        addr: SocketAddr,
        config: ConnectionConfig,
    ) {
        tracing::info!(peer = ?addr, "New WebSocket connection");

        let ws_stream = match tokio_tungstenite::accept_async(stream).await {
            Ok(ws) => ws,
            Err(e) => {
                tracing::error!(peer = ?addr, error = ?e, "Failed to accept WebSocket connection");
                return;
            }
        };

        tracing::info!(peer = ?addr, "WebSocket connection accepted");

        let (tx, rx) = unbounded();

        // Initialize with empty subscriptions
        peer_map
            .lock()
            .unwrap()
            .insert(addr, (tx, ClientSubscription::new()));

        let (outgoing, incoming) = ws_stream.split();

        let broadcast_incoming = incoming.try_for_each(|msg| {
            if let Ok(text) = msg.to_text() {
                tracing::debug!(peer = ?addr, message = ?text, "Received message");

                if let Ok(sub_msg) = serde_json::from_str::<SubscriptionMessage>(text) {
                    // Check if special subscriptions are being used when not allowed
                    if !config.enable_special_subscriptions {
                        let has_special = sub_msg.params.mints.iter().any(|mint| {
                            crate::subscription_types::SpecialSubscription::from_mint(mint)
                                .is_some()
                        });

                        if has_special {
                            tracing::warn!(
                                peer = ?addr,
                                "Rejecting subscription with special mints - feature not enabled"
                            );
                            return future::ok(());
                        }
                    }

                    let mut peers = peer_map.lock().unwrap();
                    if let Some((_, subscription)) = peers.get_mut(&addr) {
                        let op = sub_msg.op.clone();
                        subscription.apply_subscription(sub_msg.op, sub_msg.params);
                        tracing::info!(
                            peer = ?addr,
                            op = ?op,
                            mints = ?subscription.mints.len(),
                            event_types = ?subscription.event_types.len(),
                            kline_intervals = ?subscription.kline_intervals.len(),
                            "Updated subscription"
                        );
                    }
                } else {
                    tracing::warn!(peer = ?addr, "Invalid subscription message format");
                }
            }

            future::ok(())
        });

        let receive_from_others = rx.map(Ok).forward(outgoing);

        pin_mut!(broadcast_incoming, receive_from_others);

        future::select(broadcast_incoming, receive_from_others).await;

        tracing::info!(peer = ?addr, "WebSocket connection closed");
        peer_map.lock().unwrap().remove(&addr);
    }

    fn should_forward_message(
        subscription: &ClientSubscription,
        channel: &str,
        payload: &str,
    ) -> bool {
        // Parse channel to determine message type
        // Expected formats: /ws_pusher/trades/all, /ws_pusher/klines/1m, etc.

        if channel.contains("/trades/") {
            // Try to parse as token event first (Redis payload format)
            if let Ok(token_event) = serde_json::from_str::<TokenEvent>(payload) {
                let trade_event = match &token_event {
                    TokenEvent::Buy(te) => Some(te),
                    TokenEvent::Sell(te) => Some(te),
                    TokenEvent::Swap(te) => Some(te),
                    TokenEvent::Create(_) => None, // Creation events don't have trade data
                };

                if let Some(trade_event) = trade_event {
                    let (mint, is_pumpfun) = match trade_event {
                        TokenTradeEvent::PumpFun(event) => (&event.mint, true),
                        TokenTradeEvent::RayAMMv4(event) => {
                            // For RayAMMv4, we can use either input or output token mint
                            // Here we'll use the input token mint for subscription matching
                            (&event.input_token_mint, false)
                        }
                        TokenTradeEvent::MetDLMM(event) => {
                            // Using the input token mint for MetDLMM events as is
                            // the case with RayAMMv4
                            (&event.input_token_mint, false)
                        }
                    };
                    return subscription.should_receive_trade_for_dex(mint, is_pumpfun);
                }
            }
        } else if channel.contains("/klines/") {
            // Extract interval from channel (e.g., /ws_pusher/klines/1m -> 1m)
            if let Some(interval_str) = channel.split('/').last() {
                // Try to parse as K-line event
                if let Ok(kline_event) = serde_json::from_str::<KLineEvent>(payload) {
                    // Parse interval string to KLineInterval
                    if let Ok(interval_json) = serde_json::to_value(interval_str) {
                        if let Ok(interval) = serde_json::from_value::<KLineInterval>(interval_json)
                        {
                            return subscription.should_receive_kline(&kline_event.mint, interval);
                        }
                    }
                }
            }
        }

        false
    }

    pub async fn run(&mut self) -> anyhow::Result<()> {
        tracing::info!(uri = ?self.ws_listen_addr, "Running WebSocket service");

        let state = PeerMap::new(Mutex::new(HashMap::new()));
        let conn_config = ConnectionConfig {
            enable_special_subscriptions: self.enable_special_subscriptions,
        };

        let listener = TcpListener::bind(&self.ws_listen_addr.clone())
            .await
            .map_err(|e| anyhow::anyhow!("Failed to bind to address: {}", e))?;

        tracing::info!(listen_addr = ?self.ws_listen_addr, "WebSocket server listening");

        tracing::info!(redis_url = ?self.redis_config.url, "Connecting to Redis");
        let redis_client = redis::Client::open(format!("{}", self.redis_config.url))?;

        let (mut sink, mut stream) = redis_client.get_async_pubsub().await?.split();

        // Subscribe to all configured channels
        sink.subscribe(
            &self
                .redis_config
                .channels
                .iter()
                .map(|q| q.name.as_str())
                .collect::<Vec<_>>(),
        )
        .await?;

        tokio::select! {
            _ = async {
                while let Ok((stream, addr)) = listener.accept().await {
                    let config = conn_config.clone();
                    tokio::spawn(SubnMux::handle_connection(state.clone(), stream, addr, config));
                }
            } => {
                tracing::info!("WebSocket server stopped accepting new connections");
            },
            _ = async {
                while let Some(msg) = stream.next().await {
                    let channel = msg.get_channel_name().to_string();
                    let payload: String = match msg.get_payload() {
                        Ok(p) => p,
                        Err(e) => {
                            tracing::error!(error = ?e, "Failed to get payload from Redis message");
                            continue;
                        }
                    };

                    tracing::debug!(channel = ?channel, "Received message from Redis");

                    // Add specific debug logging for trade events
                    if channel.contains("/trades/") {
                        if let Ok(token_event) = serde_json::from_str::<TokenEvent>(&payload) {
                            let (trade_event, event_type) = match &token_event {
                                TokenEvent::Buy(te) => (te, "Buy"),
                                TokenEvent::Sell(te) => (te, "Sell"),
                                TokenEvent::Swap(te) => (te, "Swap"),
                                TokenEvent::Create(_) => {
                                    tracing::debug!(channel = ?channel, "Received token creation event");
                                    continue;
                                }
                            };
                            let mint = match trade_event {
                                TokenTradeEvent::PumpFun(event) => &event.mint,
                                TokenTradeEvent::RayAMMv4(event) => &event.input_token_mint,
                                TokenTradeEvent::MetDLMM(event) => &event.input_token_mint,
                            };
                            tracing::debug!(
                                channel = ?channel,
                                mint = ?mint,
                                event_type = event_type,
                                "Received trade event from Redis pubsub"
                            );
                        } else {
                            tracing::warn!(
                                channel = ?channel,
                                payload_len = payload.len(),
                                payload = ?payload,
                                "Failed to parse trade event from Redis pubsub"
                            );
                        }
                    }

                    let peers = state.lock().unwrap();
                    let mut successful_forwards = 0;
                    let mut total_peers = 0;

                    for (addr, (tx, subscription)) in peers.iter() {
                        total_peers += 1;

                        if Self::should_forward_message(subscription, &channel, &payload) {
                            if let Err(e) = tx.unbounded_send(
                                tokio_tungstenite::tungstenite::Message::Text(
                                    Utf8Bytes::from(payload.clone())
                                )
                            ) {
                                tracing::error!(
                                    peer = ?addr,
                                    error = ?e,
                                    "Failed to send message to WebSocket client"
                                );
                            } else {
                                successful_forwards += 1;
                            }
                        }
                    }

                    if successful_forwards > 0 {
                        tracing::debug!(
                            channel = ?channel,
                            forwarded_to = successful_forwards,
                            total_peers = total_peers,
                            "Message forwarded to clients"
                        );
                    }
                }
            } => {
                tracing::info!("Redis message receiver stopped");
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subscription_types::ClientSubscription;
    use trading_types::{EventType, TokenEvent, TokenTradeEvent};

    #[test]
    fn test_parse_raydium_trade_event_from_redis() {
        // Real Redis message example for RayAMMv4 trade event
        let redis_payload = r#"{"sell":{"base":{"dex":"RayAMMv4","signature":"5iTWyYPfXydKA1ktqfsqQ9yW8Y47Go3NwPW5DetxLfyrWgPqux3R6bdPWbCLuxWVfXuHQhKfrKc7BH2CbdNU9nHC","traderPublicKey":"JBWCfZ1SgyY794PAYp4gs8RHDBhg5DsEe78mB1xbLCFV","timestamp":1749473431000,"slot":345659801,"txType":"swap"},"direction":"BaseIn","market":"3r6zBWaygfGXCVtFjKKKWdCetie5Jf33j8eR69aAPU97","inputTokenMint":"So11111111111111111111111111111111111111112","outputTokenMint":"8ngLpPnWTugAMLt36aBNaqXU7ubANCbAh4VwuqGA1n3j","qtyIn":47642271,"qtyOut":35745558}}"#;

        // Test parsing as TokenEvent (top-level)
        let token_event = serde_json::from_str::<TokenEvent>(redis_payload)
            .expect("Should parse valid RayAMMv4 trade event");

        // Verify it's a Sell event
        match token_event {
            TokenEvent::Sell(trade_event) => {
                // Verify it's a RayAMMv4 event
                match trade_event {
                    TokenTradeEvent::RayAMMv4(ray_event) => {
                        assert_eq!(
                            ray_event.base.signature,
                            "5iTWyYPfXydKA1ktqfsqQ9yW8Y47Go3NwPW5DetxLfyrWgPqux3R6bdPWbCLuxWVfXuHQhKfrKc7BH2CbdNU9nHC"
                        );
                        assert_eq!(
                            ray_event.base.trader_public_key,
                            "JBWCfZ1SgyY794PAYp4gs8RHDBhg5DsEe78mB1xbLCFV"
                        );
                        assert_eq!(
                            ray_event.input_token_mint,
                            "So11111111111111111111111111111111111111112"
                        );
                        assert_eq!(
                            ray_event.output_token_mint,
                            "8ngLpPnWTugAMLt36aBNaqXU7ubANCbAh4VwuqGA1n3j"
                        );
                        assert_eq!(ray_event.qty_in, 47642271);
                        assert_eq!(ray_event.qty_out, 35745558);
                        assert_eq!(
                            ray_event.market,
                            "3r6zBWaygfGXCVtFjKKKWdCetie5Jf33j8eR69aAPU97"
                        );
                        assert_eq!(
                            ray_event.direction,
                            trading_types::RayAMMv4TradeSwapDirection::BaseIn
                        );
                    }
                    TokenTradeEvent::PumpFun(_) => panic!("Expected RayAMMv4 event, got PumpFun"),
                    TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                        panic!(
                            "Expected RayAMMv4 event, got MetDLMM: {:?}",
                            met_dlmmtrade_event
                        );
                    }
                }
            }
            _ => panic!("Expected Sell event, got {:?}", token_event),
        }
    }

    #[test]
    fn test_parse_raydium_trade_event_as_token_trade_event() {
        // Test parsing the inner trade event directly
        let trade_payload = r#"{"base":{"dex":"RayAMMv4","signature":"5iTWyYPfXydKA1ktqfsqQ9yW8Y47Go3NwPW5DetxLfyrWgPqux3R6bdPWbCLuxWVfXuHQhKfrKc7BH2CbdNU9nHC","traderPublicKey":"JBWCfZ1SgyY794PAYp4gs8RHDBhg5DsEe78mB1xbLCFV","timestamp":1749473431000,"slot":345659801,"txType":"swap"},"direction":"BaseIn","market":"3r6zBWaygfGXCVtFjKKKWdCetie5Jf33j8eR69aAPU97","inputTokenMint":"So11111111111111111111111111111111111111112","outputTokenMint":"8ngLpPnWTugAMLt36aBNaqXU7ubANCbAh4VwuqGA1n3j","qtyIn":47642271,"qtyOut":35745558}"#;

        let trade_event = serde_json::from_str::<TokenTradeEvent>(trade_payload)
            .expect("Should parse valid RayAMMv4 trade event");

        match trade_event {
            TokenTradeEvent::RayAMMv4(ray_event) => {
                assert_eq!(
                    ray_event.input_token_mint,
                    "So11111111111111111111111111111111111111112"
                );
                assert_eq!(
                    ray_event.output_token_mint,
                    "8ngLpPnWTugAMLt36aBNaqXU7ubANCbAh4VwuqGA1n3j"
                );
            }
            TokenTradeEvent::PumpFun(_) => panic!("Expected RayAMMv4 event"),
            TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                panic!(
                    "Expected RayAMMv4 event, got MetDLMM: {:?}",
                    met_dlmmtrade_event
                );
            }
        }
    }

    #[test]
    fn test_should_forward_message_with_raydium_trade() {
        let redis_payload = r#"{"sell":{"base":{"dex":"RayAMMv4","signature":"5iTWyYPfXydKA1ktqfsqQ9yW8Y47Go3NwPW5DetxLfyrWgPqux3R6bdPWbCLuxWVfXuHQhKfrKc7BH2CbdNU9nHC","traderPublicKey":"JBWCfZ1SgyY794PAYp4gs8RHDBhg5DsEe78mB1xbLCFV","timestamp":1749473431000,"slot":345659801,"txType":"swap"},"direction":"BaseIn","market":"3r6zBWaygfGXCVtFjKKKWdCetie5Jf33j8eR69aAPU97","inputTokenMint":"So11111111111111111111111111111111111111112","outputTokenMint":"8ngLpPnWTugAMLt36aBNaqXU7ubANCbAh4VwuqGA1n3j","qtyIn":47642271,"qtyOut":35745558}}"#;

        // Create a subscription that should receive this trade
        let mut subscription = ClientSubscription::new();
        subscription
            .mints
            .insert("So11111111111111111111111111111111111111112".to_string());
        subscription.event_types.insert(EventType::Trade);

        // Test with a trades channel
        let channel = "/tx_sub/trades/pubsub";
        assert!(SubnMux::should_forward_message(
            &subscription,
            channel,
            redis_payload
        ));

        // Test with subscription that doesn't have the mint
        let mut subscription_no_mint = ClientSubscription::new();
        subscription_no_mint
            .mints
            .insert("different_mint".to_string());
        subscription_no_mint.event_types.insert(EventType::Trade);

        assert!(!SubnMux::should_forward_message(
            &subscription_no_mint,
            channel,
            redis_payload
        ));

        // Test with subscription that doesn't have Trade event type
        let mut subscription_no_trade = ClientSubscription::new();
        subscription_no_trade
            .mints
            .insert("So11111111111111111111111111111111111111112".to_string());
        subscription_no_trade.event_types.insert(EventType::KLine);

        assert!(!SubnMux::should_forward_message(
            &subscription_no_trade,
            channel,
            redis_payload
        ));
    }

    #[test]
    fn test_should_forward_message_invalid_json() {
        let invalid_payload = r#"{"invalid": "json structure"}"#;

        let mut subscription = ClientSubscription::new();
        subscription.mints.insert("any_mint".to_string());
        subscription.event_types.insert(EventType::Trade);

        let channel = "/tx_sub/trades/pubsub";

        // Should return false for invalid JSON that can't be parsed as TokenEvent
        assert!(!SubnMux::should_forward_message(
            &subscription,
            channel,
            invalid_payload
        ));
    }

    #[test]
    fn test_parse_pumpfun_trade_event_from_redis() {
        // Real Redis message example for PumpFun trade event
        let redis_payload = r#"{"buy":{"base":{"dex":"PumpFun","signature":"5fUVrUKKfNZtfYU6o7rUnxP8pV6E4B23REiaL2QJRbzXJX1R9o28dPDt5s2yUQpVeXX1t7dMfHtjLzkn8gozZPFu","traderPublicKey":"Dv3J24Dm1Jm7iWFPx8obsQSvtP1EqG6hpJMqHxSGQHNv","timestamp":1749473411000,"slot":345659801,"txType":"buy"},"mint":"PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump","tokenAmount":39093000000.0,"solAmount":37.4,"newTokenBalance":null,"bondingCurveKey":null,"vTokensInBondingCurve":309261965003426.0,"vSolInBondingCurve":104086515164.0,"marketCapSol":null,"realSolReserves":74086515164.0,"realTokenReserves":29361965003426.0,"feeRecipient":"7VtfL8fvgNfhz17qKRMjzQEXgbdpnHHHQRh54R9jP2RJ","feeBasisPoints":95,"feeAmount":124979.0,"creator":"FVZK11WNMH1NYFZKp9vQcS2AvKpug5eo4Rbm5BaRDEuP","creatorFeeBasisPoints":5,"creatorFeeAmount":6578.0}}"#;

        // Test parsing as TokenEvent (top-level)
        let token_event = serde_json::from_str::<TokenEvent>(redis_payload)
            .expect("Should parse valid PumpFun trade event");

        // Verify it's a Buy event
        match token_event {
            TokenEvent::Buy(trade_event) => {
                // Verify it's a PumpFun event
                match trade_event {
                    TokenTradeEvent::PumpFun(pump_event) => {
                        assert_eq!(
                            pump_event.base.signature,
                            "5fUVrUKKfNZtfYU6o7rUnxP8pV6E4B23REiaL2QJRbzXJX1R9o28dPDt5s2yUQpVeXX1t7dMfHtjLzkn8gozZPFu"
                        );
                        assert_eq!(
                            pump_event.base.trader_public_key,
                            "Dv3J24Dm1Jm7iWFPx8obsQSvtP1EqG6hpJMqHxSGQHNv"
                        );
                        assert_eq!(
                            pump_event.mint,
                            "PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump"
                        );
                        assert_eq!(pump_event.token_amount, 39093000000.0);
                        assert_eq!(
                            pump_event.v_tokens_in_bonding_curve,
                            Some(309261965003426.0)
                        );
                        assert_eq!(pump_event.v_sol_in_bonding_curve, Some(104086515164.0));
                        assert_eq!(pump_event.real_sol_reserves, Some(74086515164.0));
                        assert_eq!(pump_event.real_token_reserves, Some(29361965003426.0));
                        assert_eq!(pump_event.fee_basis_points, Some(95));
                        assert_eq!(pump_event.fee_amount, Some(124979.0));
                        assert_eq!(pump_event.creator_fee_basis_points, Some(5));
                        assert_eq!(pump_event.creator_fee_amount, Some(6578.0));
                        assert_eq!(pump_event.base.dex, trading_types::Dex::PumpFun);
                    }
                    TokenTradeEvent::RayAMMv4(_) => panic!("Expected PumpFun event, got RayAMMv4"),
                    TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => {
                        panic!(
                            "Expected PumpFun event, got MetDLMM: {:?}",
                            met_dlmmtrade_event
                        );
                    }
                }
            }
            _ => panic!("Expected Buy event, got {:?}", token_event),
        }
    }

    #[test]
    fn test_parse_pumpfun_trade_event_as_token_trade_event() {
        // Test parsing the inner trade event directly
        let trade_payload = r#"{"base":{"dex":"PumpFun","signature":"5fUVrUKKfNZtfYU6o7rUnxP8pV6E4B23REiaL2QJRbzXJX1R9o28dPDt5s2yUQpVeXX1t7dMfHtjLzkn8gozZPFu","traderPublicKey":"Dv3J24Dm1Jm7iWFPx8obsQSvtP1EqG6hpJMqHxSGQHNv","timestamp":1749473411000,"slot":345659801,"txType":"buy"},"mint":"PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump","tokenAmount":39093000000.0,"solAmount":37.4,"newTokenBalance":null,"bondingCurveKey":null,"vTokensInBondingCurve":309261965003426.0,"vSolInBondingCurve":104086515164.0,"marketCapSol":null,"realSolReserves":74086515164.0,"realTokenReserves":29361965003426.0,"feeRecipient":"7VtfL8fvgNfhz17qKRMjzQEXgbdpnHHHQRh54R9jP2RJ","feeBasisPoints":95,"feeAmount":124979.0,"creator":"FVZK11WNMH1NYFZKp9vQcS2AvKpug5eo4Rbm5BaRDEuP","creatorFeeBasisPoints":5,"creatorFeeAmount":6578.0}"#;

        let trade_event = serde_json::from_str::<TokenTradeEvent>(trade_payload)
            .expect("Should parse valid PumpFun trade event");

        match trade_event {
            TokenTradeEvent::PumpFun(pump_event) => {
                assert_eq!(
                    pump_event.mint,
                    "PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump"
                );
                assert_eq!(pump_event.token_amount, 39093000000.0);
            }
            TokenTradeEvent::RayAMMv4(_) => panic!("Expected PumpFun event"),
            TokenTradeEvent::MetDLMM(_) => {
                panic!("Expected PumpFun event, got MetDLMM");
            }
        }
    }

    #[test]
    fn test_should_forward_message_with_pumpfun_trade() {
        let redis_payload = r#"{"buy":{"base":{"dex":"PumpFun","signature":"5fUVrUKKfNZtfYU6o7rUnxP8pV6E4B23REiaL2QJRbzXJX1R9o28dPDt5s2yUQpVeXX1t7dMfHtjLzkn8gozZPFu","traderPublicKey":"Dv3J24Dm1Jm7iWFPx8obsQSvtP1EqG6hpJMqHxSGQHNv","timestamp":1749473411000,"slot":345659801,"txType":"buy"},"mint":"PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump","tokenAmount":39093000000.0,"solAmount":37.4,"newTokenBalance":null,"bondingCurveKey":null,"vTokensInBondingCurve":309261965003426.0,"vSolInBondingCurve":104086515164.0,"marketCapSol":null,"realSolReserves":74086515164.0,"realTokenReserves":29361965003426.0,"feeRecipient":"7VtfL8fvgNfhz17qKRMjzQEXgbdpnHHHQRh54R9jP2RJ","feeBasisPoints":95,"feeAmount":124979.0,"creator":"FVZK11WNMH1NYFZKp9vQcS2AvKpug5eo4Rbm5BaRDEuP","creatorFeeBasisPoints":5,"creatorFeeAmount":6578.0}}"#;

        // Create a subscription that should receive this trade
        let mut subscription = ClientSubscription::new();
        subscription
            .mints
            .insert("PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump".to_string());
        subscription.event_types.insert(EventType::Trade);

        // Test with a trades channel
        let channel = "/tx_sub/trades/pubsub";
        assert!(SubnMux::should_forward_message(
            &subscription,
            channel,
            redis_payload
        ));

        // Test with subscription that doesn't have the mint
        let mut subscription_no_mint = ClientSubscription::new();
        subscription_no_mint
            .mints
            .insert("different_mint".to_string());
        subscription_no_mint.event_types.insert(EventType::Trade);

        assert!(!SubnMux::should_forward_message(
            &subscription_no_mint,
            channel,
            redis_payload
        ));

        // Test with subscription that doesn't have Trade event type
        let mut subscription_no_trade = ClientSubscription::new();
        subscription_no_trade
            .mints
            .insert("PukXaDdNeTnMzFNsfdkFDiGkh4A325Y3tsKFZPMpump".to_string());
        subscription_no_trade.event_types.insert(EventType::KLine);

        assert!(!SubnMux::should_forward_message(
            &subscription_no_trade,
            channel,
            redis_payload
        ));
    }

    #[test]
    fn test_should_forward_message_non_trades_channel() {
        let redis_payload = r#"{"sell":{"base":{"dex":"RayAMMv4","signature":"test","traderPublicKey":"test","timestamp":1749473431000,"slot":345659801,"txType":"swap"},"direction":"BaseIn","market":"test","inputTokenMint":"So11111111111111111111111111111111111111112","outputTokenMint":"test","qtyIn":1000,"qtyOut":1000}}"#;

        let mut subscription = ClientSubscription::new();
        subscription
            .mints
            .insert("So11111111111111111111111111111111111111112".to_string());
        subscription.event_types.insert(EventType::Trade);

        // Test with non-trades channel
        let channel = "/some/other/channel";
        assert!(!SubnMux::should_forward_message(
            &subscription,
            channel,
            redis_payload
        ));
    }
}
