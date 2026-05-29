# ws-pusher Service Architecture

## Overview

The ws-pusher service is a real-time event distribution system that bridges Redis pub/sub channels and WebSocket clients. It consumes trading and K-line events from Redis and selectively forwards them to connected clients based on their subscriptions.

## Core Components

### 1. App Module (`app.rs`)
- **AppConfig**: Manages service configuration loaded from YAML
  - WebSocket server settings (address, optional base_path)
  - Redis connection details and channel subscriptions
  - Optional metrics server configuration
- **App**: Main application orchestrator that initializes and runs all components

### 2. Subscription Module (`subscription.rs`)
- **SubnMux**: Core multiplexer managing WebSocket server and Redis subscriptions
  - Accepts WebSocket connections from clients
  - Maintains peer connection state in thread-safe `PeerMap`
  - Subscribes to configured Redis channels
  - Routes messages from Redis to appropriate clients based on subscriptions

### 3. Subscription Types (`subscription_types.rs`)
- **SubscriptionMessage**: WebSocket protocol for client subscription management
- **ClientSubscription**: Internal state tracking per-client subscriptions
  - Token mints (HashSet of addresses)
  - Event types (Trade, KLine)
  - K-line intervals for granular time-based data

### 4. Metrics Module (`metrics.rs`)
- Prometheus metrics exposition
- Tracks operational metrics: messages forwarded, active subscriptions, failures

## Data Flow

```
Redis Pub/Sub Channels → ws-pusher → WebSocket Clients
     ↓                       ↓              ↓
Trade Events           Subscription     Filtered Events
K-line Events          Management       Based on Client
                                       Subscriptions
```

1. **Input**: Service subscribes to Redis channels configured in YAML
2. **Processing**: 
   - Parses incoming TokenEvent (trades) and KLineEvent (candlesticks)
   - Matches events against client subscriptions (mint + event type)
3. **Output**: Forwards matching events to subscribed WebSocket clients

## Event Types

### Trade Events (TokenEvent)
- **Create**: Token creation events
- **Buy/Sell/Swap**: Trading events from:
  - PumpFun DEX (bonding curve trades)
  - Raydium AMM v4 (AMM swaps)

### K-line Events (KLineEvent)
- Candlestick data for various intervals: 1s, 5s, 15s, 1m, 5m, 15m, 30m, 1h, 4h, 1d
- Each event contains mint address and OHLCV data

## Client Subscription Protocol

Clients control subscriptions via WebSocket messages:

```json
{
  "op": "subscribe",
  "params": {
    "mints": ["token_mint_1", "token_mint_2"],
    "event_types": ["trade", "kline"],
    "kline_intervals": ["1m", "5m"]  // Optional for K-line subscriptions
  }
}
```

### Special Subscriptions (Testing Only)

When `enable_special_subscriptions` is set to `true` in the configuration, clients can use special mint values:
- `"all"` - Subscribe to all events from all DEXes
- `"all_pumpfun"` - Subscribe to all events from PumpFun DEX only
- `"all_raydium"` - Subscribe to all events from Raydium AMM only

These special subscriptions are intended for testing and debugging purposes only and should not be enabled in production environments.

## Key Features

1. **Selective Streaming**: Clients only receive events for subscribed mints and types
2. **Real-time Distribution**: Low-latency forwarding from Redis to WebSocket
3. **Scalability**: Independent client connections allow horizontal scaling
4. **Monitoring**: Prometheus metrics for operational visibility
5. **Reverse Proxy Support**: Optional base_path configuration for deployment flexibility
