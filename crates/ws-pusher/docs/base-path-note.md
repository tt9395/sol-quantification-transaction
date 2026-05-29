# Base Path Support Note

## Current Implementation

The ws-pusher service now has configuration support for a `base_path` option in the WebSocket config:

```yaml
websocket:
  listen_addr: "0.0.0.0:8081"
  base_path: "/ws-pusher"
```

## Limitation

The current implementation using `tokio_tungstenite::accept_async` does not have access to the HTTP request path during the WebSocket upgrade handshake. This means the `base_path` configuration is stored but not actively used for path routing.

## How It Works with Reverse Proxy

When running behind a reverse proxy (like Traefik in Kubernetes):

1. The ingress is configured with path `/ws-pusher/`
2. Clients connect to `wss://api-test.alpha.dev/ws-pusher/`
3. Traefik forwards the request to the ws-pusher service on port 8081
4. The WebSocket upgrade happens at the root path `/`

This works because:
- Traefik maintains the WebSocket connection after the initial HTTP upgrade
- The path routing is handled at the ingress level
- The backend service doesn't need to know about the base path for WebSocket connections

## Future Enhancement

To properly handle base paths within the application (similar to api-server), we would need to:

1. Switch to a WebSocket library that provides HTTP request access (like `warp` or `axum`)
2. Implement custom HTTP upgrade handling
3. Strip the base path before processing WebSocket frames

For now, the reverse proxy approach works well for production deployments.