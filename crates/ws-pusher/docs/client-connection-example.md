# WebSocket Client Connection Examples

## Direct Connection (Development)

When connecting directly to the ws-pusher service:

```javascript
const ws = new WebSocket('ws://localhost:8081');
```

## Through Reverse Proxy (Production)

When connecting through the Kubernetes ingress:

```javascript
const ws = new WebSocket('wss://api-test.alpha.dev/ws-pusher/');
```

## Subscription Message Format

After connecting, send subscription messages:

```json
{
  "op": "subscribe",
  "params": {
    "mints": ["So11111111111111111111111111111111111111112"],
    "event_types": ["trade"],
    "kline_intervals": ["1m", "5m"]
  }
}
```

## Testing with wscat

```bash
# Direct connection
wscat -c ws://localhost:8081

# Through reverse proxy
wscat -c wss://api-test.alpha.dev/ws-pusher/

# Send subscription
> {"op":"subscribe","params":{"mints":["So11111111111111111111111111111111111111112"],"event_types":["trade"]}}
```