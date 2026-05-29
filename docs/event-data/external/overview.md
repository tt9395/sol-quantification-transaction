# Trade Data System API Documentation

## Overview

The Trade Data System provides comprehensive APIs for accessing trading data from the Solana blockchain, with a focus on pump.fun token trading. The system consists of two main API services:

1. **Trade Data HTTP API** - RESTful API for querying historical trade data
2. **WebSocket API** - Real-time streaming of trade events and market data

## Table of Contents

### [Event HTTP API](./event-http-api.md)
REST API for accessing historical trade event data for pump.fun tokens on Solana.

**Key Features:**
- Query trade events by token mint address
- Time-range based queries with pagination support
- Price and volume data with high precision
- Error handling with detailed error codes

**Base URL**: `https://api-test.alpha.dev/trade-data`

### [WebSocket API](./websocket-api.md)
Real-time WebSocket service for streaming trade events and market data.

**Key Features:**
- Real-time trade event streaming
- K-line (candlestick) data support
- Flexible subscription management
- Support for multiple token subscriptions
- Special subscription types for filtered event streams

**WebSocket URL**: `wss://api-test.alpha.dev/ws-pusher/`

## Quick Start

### HTTP API Example
```bash
# Get recent trades for a token
curl "https://api-test.alpha.dev/trade-data/api/v1/trades/8nx7NiwJTgEkXb1dwpWPFDEGgNhsKfVWtiwo2dJhpump?start_time=2025-06-05T13:40:00Z&end_time=2025-06-05T13:45:00Z"
```

### WebSocket Example
```javascript
const ws = new WebSocket('wss://api-test.alpha.dev/ws-pusher/');

ws.on('open', () => {
  ws.send(JSON.stringify({
    op: 'subscribe',
    params: {
      mints: ['So11111111111111111111111111111111111111112'],
      event_types: ['trade']
    }
  }));
});
```

## Authentication

Currently, no authentication is required for either API service.

## Support

For issues or questions:
- Check the individual API documentation pages for detailed information
- Review error codes and troubleshooting guides
- Contact the development team for additional support
