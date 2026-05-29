# WebSocket API Documentation

## Overview

The WebSocket API (ws-pusher) provides real-time streaming of trade events and market data for Solana tokens. It subscribes to Redis channels and pushes relevant events to connected WebSocket clients based on their subscriptions.

**WebSocket URL**: `wss://api-test.alpha.dev/ws-pusher/`

## Connection

### Basic Connection

```javascript
const ws = new WebSocket('wss://api-test.alpha.dev/ws-pusher/');

ws.on('open', () => {
  console.log('Connected to WebSocket');
});

ws.on('message', (data) => {
  const event = JSON.parse(data);
  console.log('Received event:', event);
});

ws.on('close', () => {
  console.log('Disconnected from WebSocket');
});
```

### Connection with Base Path

When connecting through a reverse proxy:

```javascript
const ws = new WebSocket('wss://api-test.alpha.dev/ws-pusher/');
```

## Subscription Management

### Subscribe to Events

To receive events, send a subscription message after connecting:

```json
{
  "op": "subscribe",
  "params": {
    "mints": ["So11111111111111111111111111111111111111112"],
    "event_types": ["trade", "kline"]
  }
}
```

**Parameters**:
- `op` (string) - Operation type, must be "subscribe"
- `params` (object) - Subscription parameters
  - `mints` (array) - List of token mint addresses to subscribe to
  - `event_types` (array) - Types of events to receive: "trade" and/or "kline"

### Unsubscribe from Events

To stop receiving events for specific mints:

```json
{
  "op": "unsubscribe",
  "params": {
    "mints": ["So11111111111111111111111111111111111111112"]
  }
}
```

### Special Subscriptions

When `enable_special_subscriptions` is enabled in the server configuration (testing environments only), you can use special subscription types:

```json
{
  "op": "subscribe",
  "params": {
    "mints": ["all"],  // Subscribe to all events
    "event_types": ["trade"]
  }
}
```

**Special mint values**:
- `"all"` - Receive all events from all tokens
- `"all_pumpfun"` - Receive only PumpFun protocol events
- `"all_raydium"` - Receive only Raydium protocol events

**Note**: Special subscriptions should only be used in testing environments due to the high volume of events.

## Event Types

### Trade Events

Trade events represent token swap transactions. Events are wrapped with the transaction type as the top-level key (e.g., "buy", "sell", "create", "swap").

#### Raydium Trade Event Example

```json
{
  "sell": {
    "base": {
      "dex": "RayAMMv4",
      "signature": "Ax1WxcxJ74kzTiqN6Myb99wanBoLzcDV7JUwzWY8z7KAWWCc2sNqoLzp1vqt4g3BAmD8zZcZjYogNHmKQmrbKJ1",
      "traderPublicKey": "GhY4TeQvdmithXMJBLMVPVAXTA11VFFKkuNpByYWsNoe",
      "timestamp": 1749672963000,
      "slot": 346161421,
      "txType": "swap"
    },
    "direction": "BaseIn",
    "market": "DWb6KdvgPDZ7FX7Q7S23LLbpMsMsxvLPetoM2eQddQTv",
    "inputTokenMint": "So11111111111111111111111111111111111111112",
    "outputTokenMint": "BK1vke73n3AZY9GMVBm248L241XcgUkvvwVDubsfump",
    "qtyIn": 1134,
    "qtyOut": 2497722
  }
}
```

#### PumpFun Trade Event Example

```json
{
  "buy": {
    "base": {
      "dex": "PumpFun",
      "signature": "3MdjWE6z9Q9QmypfbpH3Q6PHqZKS6xcdsVVEy2fGLju4",
      "traderPublicKey": "8YqKDQZ6nwYY8fJSFJ6kKx5v3S3vYWn9CgBmQvT7hJxp",
      "timestamp": 1234567890000,
      "slot": 12345678,
      "txType": "swap"
    },
    "mint": "So11111111111111111111111111111111111111112",
    "amount": 1000000,
    "solAmount": 50000000,
    "tokenAmount": 1000000000,
    "isBuy": true,
    "price": 0.05,
    "marketCap": 1000000,
    "txIndex": 0
  }
}
```

#### Event Structure

**Common Base Fields** (present in all events):
- `dex` (string) - The DEX protocol: "PumpFun", "RayAMMv4", etc.
- `signature` (string) - Transaction signature
- `traderPublicKey` (string) - Public key of the trader
- `timestamp` (number) - Unix timestamp in milliseconds
- `slot` (number) - Solana slot number
- `txType` (string) - Transaction type (usually "swap")

**Raydium-specific Fields**:
- `direction` (string) - Swap direction: "BaseIn" or "BaseOut"
- `market` (string) - Raydium market address
- `inputTokenMint` (string) - Input token mint address
- `outputTokenMint` (string) - Output token mint address
- `qtyIn` (number) - Input token quantity
- `qtyOut` (number) - Output token quantity

**PumpFun-specific Fields**:
- `mint` (string) - Token mint address
- `amount` (number) - Trade amount
- `solAmount` (number) - SOL amount in lamports
- `tokenAmount` (number) - Token amount
- `isBuy` (boolean) - Whether this is a buy transaction
- `price` (number) - Token price
- `marketCap` (number) - Market capitalization
- `txIndex` (number) - Transaction index

### K-Line Events

K-line (candlestick) events provide aggregated price data:

```json
{
  "mint": "So11111111111111111111111111111111111111112",
  "timestamp": 1234567890,
  "open": 0.05,
  "high": 0.055,
  "low": 0.048,
  "close": 0.052,
  "volume": 1000000,
  "interval": "1m"
}
```

## Example Implementation

### Node.js Client

```javascript
const WebSocket = require('ws');

class TradingDataClient {
  constructor(url) {
    this.url = url;
    this.ws = null;
    this.subscriptions = new Set();
  }

  connect() {
    this.ws = new WebSocket(this.url);

    this.ws.on('open', () => {
      console.log('Connected to WebSocket');
      // Resubscribe to previous subscriptions if reconnecting
      this.subscriptions.forEach(sub => {
        this.ws.send(sub);
      });
    });

    this.ws.on('message', (data) => {
      const event = JSON.parse(data);
      this.handleEvent(event);
    });

    this.ws.on('error', (error) => {
      console.error('WebSocket error:', error);
    });

    this.ws.on('close', () => {
      console.log('Disconnected from WebSocket');
      // Implement reconnection logic here
      setTimeout(() => this.connect(), 5000);
    });
  }

  subscribe(mints, eventTypes = ['trade']) {
    const message = JSON.stringify({
      op: 'subscribe',
      params: {
        mints: mints,
        event_types: eventTypes
      }
    });
    
    this.subscriptions.add(message);
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(message);
    }
  }

  handleEvent(rawEvent) {
    // Extract the event type (buy, sell, create, swap, etc.)
    const eventKeys = Object.keys(rawEvent);
    const eventType = eventKeys[0];
    const event = rawEvent[eventType];
    
    if (!event || !event.base) {
      console.log('Unknown event format:', rawEvent);
      return;
    }
    
    // Process based on DEX type
    const dexType = event.base.dex;
    
    if (dexType === 'PumpFun') {
      console.log(`PumpFun ${eventType}:`, {
        mint: event.mint,
        price: event.price,
        amount: event.amount,
        isBuy: event.isBuy,
        trader: event.base.traderPublicKey
      });
    } else if (dexType === 'RayAMMv4') {
      console.log(`Raydium ${eventType}:`, {
        inputMint: event.inputTokenMint,
        outputMint: event.outputTokenMint,
        qtyIn: event.qtyIn,
        qtyOut: event.qtyOut,
        trader: event.base.traderPublicKey
      });
    } else if (event.mint && event.interval) {
      console.log('K-line data:', event);
    }
  }
}

// Usage
const client = new TradingDataClient('wss://api-test.alpha.dev/ws-pusher/');
client.connect();
client.subscribe(['So11111111111111111111111111111111111111112'], ['trade', 'kline']);
```

## Testing

### Integration Tests

The ws-pusher service includes comprehensive integration tests. See the [integration test README](https://github.com/yourusername/yourrepo/tree/main/crates/ws-pusher/tests/integration/README.md) for detailed testing instructions.

### Quick Test Commands

```bash
# Test basic connection
npm test

# Test with specific token mints
TOKEN_MINTS=So11111111111111111111111111111111111111112 npm run test:events

# Test special subscriptions (testing environments only)
SUBSCRIPTION_TYPE=all npm run test:special
```

## Troubleshooting

### Connection Issues

1. **WebSocket connection fails**:
   - Verify the WebSocket URL is correct
   - Check if the service is running and accessible
   - Ensure no firewall or proxy is blocking WebSocket connections

2. **Connected but no messages received**:
   - Verify subscription message format is correct
   - Ensure the token mints are valid Solana addresses
   - Check if there is actual trading activity for the subscribed tokens
   - Enable debug logging to see detailed connection information

### Message Format Issues

1. **Invalid subscription message**:
   - Ensure `op` field is exactly "subscribe" or "unsubscribe"
   - Verify `mints` is an array of valid mint addresses
   - Check `event_types` contains only "trade" and/or "kline"

2. **Malformed events**:
   - All events are JSON objects
   - Trade events have either "PumpFun" or "Raydium" as the top-level key
   - K-line events have "mint" and "interval" fields

## Performance Considerations

- Each WebSocket connection maintains its own subscription state
- The service efficiently filters events based on active subscriptions
- For high-volume applications, consider:
  - Limiting the number of simultaneous mint subscriptions
  - Using separate connections for different event types
  - Implementing client-side buffering and rate limiting

## Security

- Currently no authentication is required
- All connections are treated equally
- Use WSS (WebSocket Secure) for encrypted connections in production
- Special subscriptions ("all", "all_pumpfun", "all_raydium") are disabled by default and should only be enabled in testing environments