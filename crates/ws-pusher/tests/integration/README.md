# WebSocket Pusher Integration Tests

This directory contains Node.js-based integration tests for the ws-pusher service.

## Prerequisites

- Node.js 14+ installed
- npm or yarn
- ws-pusher service running (locally or via port-forward)

## Setup

Install dependencies:

```bash
npm install
```

## Running Tests

### Basic Connection Test

Tests basic WebSocket connection and subscription:

```bash
npm test
```

### Test with Base Path

Tests connection with a base path (simulating reverse proxy):

```bash
npm run test:base-path
```

### Reverse Proxy Simulation

Tests with a local reverse proxy to simulate production setup:

```bash
npm run test:proxy
```

### Event Reception Test

Tests receiving actual trade/k-line events from Redis:

```bash
# Default test (subscribes to SOL mint)
npm run test:events
# or
just test-events

# With custom token mints (comma-separated)
TOKEN_MINTS=YourMint1,YourMint2 WS_PORT=12939 npm run test:events

# Example with popular tokens
TOKEN_MINTS=So11111111111111111111111111111111111111112,EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v npm run test:events
```

**Important**: This test requires:
1. ws-pusher connected to a Redis instance with active trade events
2. Token mints that have active trading activity
3. Use `TOKEN_MINTS` env var to specify tokens with known activity

### All Tests
2. Token mints that have active trading activity
3. Use `TOKEN_MINTS` env var to specify tokens with known activity

### Event Reception Test with Publisher

Tests event reception by publishing test data to Redis (no external data needed):

```bash
# Run test with built-in test data publisher
npm run test:events:publisher

# With custom Redis URL
REDIS_URL=redis://localhost:6379 npm run test:events:publisher

# With custom WebSocket URL
WS_URL=ws://localhost:12939 npm run test:events:publisher
```

This test:
- Publishes test trade and k-line events to Redis
- Uses a test mint address to avoid polluting real data
- Validates the entire event pipeline from Redis → ws-pusher → WebSocket client
- Does not require any external data sources


## Environment Variables

- `WS_HOST` - WebSocket server host (default: localhost)
- `WS_PORT` - WebSocket server port (default: 8081)
- `BASE_PATH` - Base path for WebSocket URL (default: empty)
- `USE_SSL` - Use wss:// instead of ws:// (default: false)
- `TOKEN_MINTS` - Comma-separated list of token mint addresses to subscribe to (default: SOL mint)

## Testing Against Different Environments

### Local Development

#### Basic Local Testing

```bash
# Start ws-pusher locally
cd ../.. && cargo run -- -c config/config.example.yml

# In another terminal, run tests
npm test
```

#### Testing with Remote Redis via SSH Port Forward

This is useful when you want to test ws-pusher locally against a development Redis instance that has real trading events.

1. **Set up SSH port forward to remote Redis**:
```bash
# Forward local port 6379 to remote Redis
ssh -L 6379:localhost:6379 user@remote-host

# Keep this connection open
```

2. **Create a local test config** (`config/config.test-remote.yml`):
```yaml
websocket:
  listen_addr: localhost:12939
  enable_special_subscriptions: true  # Enable special subscriptions for testing
redis:
  url: "redis://127.0.0.1:6379"  # Connects to forwarded port
  channels:
    - name: "/tx_sub/trades/pubsub"  # Adjust to match remote Redis channels
```

3. **Start ws-pusher with test config**:
```bash
cd ../.. && cargo run -- -c config/config.test-remote.yml
```

4. **Test with special subscriptions**:
```bash
# Test receiving all events
TOKEN_MINTS=all npm run test:events

# Test receiving only PumpFun events
SUBSCRIPTION_TYPE=all_pumpfun npm run test:special

# Test receiving only Raydium events
SUBSCRIPTION_TYPE=all_raydium npm run test:special

# Monitor event flow with specific wait time
TOKEN_MINTS=all WAIT_TIME=30000 npm run test:events
```

**Benefits of this approach**:
- Test against real trading data without deploying
- Use special subscriptions to see all events without knowing specific active mints
- Validate ws-pusher behavior with production-like data
- Debug connection and filtering issues locally

### Kubernetes (Port Forward)

```bash
# Set up port forward
kubectl port-forward svc/ws-pusher 8081:8081

# Run tests with base path
WS_URL=ws://localhost:8081/ws-pusher npm test

# Test special subscriptions (if enabled in deployment)
# Subscribe to all events
WS_URL=ws://localhost:8081/ws-pusher SUBSCRIPTION_TYPE=all npm run test:special

# Subscribe to PumpFun events only
WS_URL=ws://localhost:8081/ws-pusher SUBSCRIPTION_TYPE=all_pumpfun npm run test:special

# Subscribe to Raydium events only
WS_URL=ws://localhost:8081/ws-pusher SUBSCRIPTION_TYPE=all_raydium npm run test:special

# Use TOKEN_MINTS=all with the regular events test
WS_URL=ws://localhost:8081/ws-pusher TOKEN_MINTS=all npm run test:events
```

**Note**: Special subscriptions (`all`, `all_pumpfun`, `all_raydium`) require `enable_special_subscriptions: true` in the ws-pusher configuration. This feature should only be enabled in testing environments.

### Remote Server

```bash
WS_URL=ws://api-test.alpha.dev/ws-pusher/ SUBSCRIPTION_TYPE=all npm run test:special
WS_URL=ws://api-test.alpha.dev/ws-pusher/ npm test
```

## Test Files

- `test-ws-connection.js` - Basic WebSocket connection and subscription test
- `test-base-path.js` - Reverse proxy simulation with path stripping
- `test-receive-events.js` - Tests receiving actual trade/kline events from Redis pubsub
- `test-special-subscriptions.js` - Tests special subscription features (all, all_pumpfun, all_raydium)

## Expected Results

The tests verify:
1. WebSocket connection can be established
2. Subscription messages can be sent
3. Connection through reverse proxy works correctly
4. Message reception (skipped if no events are being published)

## Troubleshooting

### Connection Refused

If you see "ECONNREFUSED", ensure:
- ws-pusher service is running
- Correct host/port are specified
- No firewall blocking the connection

### Timeout

If tests timeout:
- Check if the service is responding
- Verify network connectivity
- Increase timeout in test scripts if needed

### Base Path Issues

If base path tests fail:
- Ensure the service is configured with the correct base_path
- Check ingress/proxy configuration
- Verify path stripping is working correctly

### No Messages Received

If the WebSocket connection works but no messages are received:

1. **Check ws-pusher configuration**: Ensure the Redis channel in config matches the channel where events are published (e.g., `/tx_sub/trades/pubsub`)

2. **Verify subscription format**: The client must subscribe with:
   ```json
   {
     "op": "subscribe",
     "params": {
       "mints": ["So11111111111111111111111111111111111111112"],
       "event_types": ["trade"]
     }
   }
   ```

3. **Check message format**: Events must be valid `TokenTradeEvent` JSON objects:
   ```json
   {
     "PumpFun": {
       "signature": "...",
       "slot": 12345,
       "timestamp": 1234567890,
       "signer": "...",
       "mint": "So11111111111111111111111111111111111111112",
       "amount": 1000000,
       "is_buy": true,
       "sol_amount": 50000000,
       "token_amount": 1000000000,
       "price": 0.05,
       "market_cap": 1000000,
       "tx_index": 0
     }
   }
   ```

4. **Enable debug logging**: Set `RUST_LOG=debug` when running ws-pusher to see detailed logs

5. **Monitor Redis manually**:
   ```bash
   redis-cli
   > SUBSCRIBE /tx_sub/trades/pubsub
   ```

6. **Run the full integration test**:
   ```bash
   npm run test:events:publisher
   ```
   This test publishes events and verifies the complete flow.
