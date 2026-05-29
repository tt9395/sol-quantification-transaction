# Trade Data API Design

## Overview

This document defines the REST API design for the trade data service, which provides HTTP endpoints for accessing historical trade events and k-line (candlestick) data. The API is designed to support frontend applications and external integrations requiring access to trading data.

## Base URL

```
https://api.example.com/api/v1
```

## Authentication

Currently no authentication required for public endpoints. Future versions may implement API key authentication.

## Common Response Format

All API responses follow a consistent structure:

```json
{
  "data": [...],           // Main response data
  "pagination": {...},     // Pagination info (when applicable)
  "error": {...}          // Error details (on failure)
}
```

## Endpoints

### 1. Trade Events

#### GET /trades/{mint}

Retrieve historical trade events for a specific token mint address.

**Path Parameters:**
- `mint` (string, required): Token mint address (e.g., "So11111111111111111111111111111111111111112")

**Query Parameters:**
- `start_time` (string, ISO 8601): Start timestamp (required)
- `end_time` (string, ISO 8601): End timestamp (required)
- `limit` (integer): Number of records to return (default: 1000, max: 10000)
- `cursor` (string): Pagination cursor for retrieving next page

**Request Example:**
```
GET /api/v1/trades/So11111111111111111111111111111111111111112?start_time=2024-01-01T00:00:00Z&end_time=2024-01-01T12:00:00Z&limit=100
```

**Response:**
```json
{
  "data": [
    {
      "mint": "So11111111111111111111111111111111111111112",
      "symbol": "SOL",
      "price": "142.50",
      "volume": "1000.0",
      "timestamp": "2024-01-01T12:00:00Z",
      "side": "buy",
      "trade_id": "abc123"
    }
  ],
  "pagination": {
    "next_cursor": "xyz789",
    "has_more": true,
    "total_count": 50000
  }
}
```

**Field Descriptions:**
- `price`: Trade execution price as decimal string
- `volume`: Trade volume as decimal string
- `side`: Trade direction ("buy" or "sell")
- `trade_id`: Unique identifier for the trade
- `timestamp`: Trade execution time in ISO 8601 format

### 2. K-Line Data (Candlesticks)

#### GET /klines/{mint}

Retrieve aggregated k-line (candlestick) data for technical analysis.

**Path Parameters:**
- `mint` (string, required): Token mint address

**Query Parameters:**
- `interval` (string, required): Time interval for aggregation
  - Supported values: `1s`, `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `12h`, `1d`
- `start_time` (string, ISO 8601): Start timestamp (required)
- `end_time` (string, ISO 8601): End timestamp (required)
- `limit` (integer): Number of candles to return (default: 500, max: 5000)
- `cursor` (string): Pagination cursor

**Request Example:**
```
GET /api/v1/klines/So11111111111111111111111111111111111111112?interval=1m&start_time=2024-01-01T00:00:00Z&end_time=2024-01-01T12:00:00Z
```

**Response:**
```json
{
  "data": [
    {
      "mint": "So11111111111111111111111111111111111111112",
      "symbol": "SOL",
      "interval": "1m",
      "open_time": "2024-01-01T12:00:00Z",
      "close_time": "2024-01-01T12:01:00Z",
      "open": "142.00",
      "high": "143.50",
      "low": "141.80",
      "close": "142.50",
      "volume": "15000.0",
      "trade_count": 45
    }
  ],
  "pagination": {
    "next_cursor": "xyz789",
    "has_more": true
  }
}
```

**Field Descriptions:**
- `open_time`: Start time of the k-line period
- `close_time`: End time of the k-line period
- `open`: Opening price for the period
- `high`: Highest price during the period
- `low`: Lowest price during the period
- `close`: Closing price for the period
- `volume`: Total volume traded during the period
- `trade_count`: Number of individual trades in the period

### 3. Tokens

#### GET /tokens

List all available tokens and their metadata.

**Query Parameters:**
- `status` (string): Filter by token status ("active", "inactive", "all")

**Response:**
```json
{
  "data": [
    {
      "mint": "So11111111111111111111111111111111111111112",
      "symbol": "SOL", 
      "name": "Solana",
      "decimals": 9,
      "status": "active",
      "last_trade_time": "2024-01-01T12:00:00Z",
      "min_trade_amount": "0.001",
      "price_precision": 2,
      "volume_precision": 3
    }
  ]
}
```

### 4. Ticker Data

#### GET /ticker/{mint}

Get latest price information and 24-hour statistics for a token.

**Path Parameters:**
- `mint` (string, required): Token mint address

**Response:**
```json
{
  "mint": "So11111111111111111111111111111111111111112",
  "symbol": "SOL",
  "price": "142.50",
  "price_change": "2.50",
  "price_change_percent": "1.78",
  "high_24h": "145.00",
  "low_24h": "138.50",
  "volume_24h": "1500000.0",
  "trade_count_24h": 12450,
  "last_update": "2024-01-01T12:00:00Z"
}
```

#### GET /ticker

Get ticker data for all active tokens.

**Response:**
```json
{
  "data": [
    {
      "mint": "So11111111111111111111111111111111111111112",
      "symbol": "SOL",
      "price": "142.50",
      "price_change": "2.50",
      "price_change_percent": "1.78",
      "high_24h": "145.00",
      "low_24h": "138.50",
      "volume_24h": "1500000.0",
      "trade_count_24h": 12450,
      "last_update": "2024-01-01T12:00:00Z"
    }
  ]
}
```

### 5. Health Check

#### GET /health

Service health check endpoint.

**Response:**
```json
{
  "status": "ok",
  "timestamp": "2024-01-01T12:00:00Z",
  "version": "1.0.0",
  "database": "connected"
}
```

## Error Handling

### Error Response Format

```json
{
  "error": {
    "code": "ERROR_CODE",
    "message": "Human readable error message",
    "details": {
      "field": "Additional context"
    }
  }
}
```

### Common Error Codes

| Code | HTTP Status | Description |
|------|-------------|-------------|
| `INVALID_MINT` | 400 | Mint address not found or invalid format |
| `INVALID_INTERVAL` | 400 | Unsupported time interval |
| `INVALID_TIME_RANGE` | 400 | Invalid start/end time or range too large |
| `MISSING_PARAMETER` | 400 | Required parameter missing |
| `RATE_LIMIT_EXCEEDED` | 429 | Too many requests |
| `INTERNAL_ERROR` | 500 | Server error |
| `DATABASE_ERROR` | 503 | Database unavailable |

### Example Error Response

```json
{
  "error": {
    "code": "INVALID_MINT",
    "message": "Mint address 'XYZ123' not found",
    "details": {
      "mint": "XYZ123",
      "available_mints": ["So11111111111111111111111111111111111111112", "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"]
    }
  }
}
```

## Rate Limiting

API endpoints are subject to rate limiting to ensure fair usage:

- **Default limit**: 1000 requests per minute per IP
- **Burst limit**: 100 requests per 10 seconds per IP

Rate limit information is included in response headers:
- `X-RateLimit-Limit`: Maximum requests allowed
- `X-RateLimit-Remaining`: Remaining requests in current window
- `X-RateLimit-Reset`: Time when the rate limit resets (Unix timestamp)

## Data Validation & Constraints

### Time Ranges
- Maximum time range for trades: 30 days
- Maximum time range for k-lines: 1 year
- Times must be in ISO 8601 format with UTC timezone

### Pagination
- Maximum page size varies by endpoint
- Cursor-based pagination for consistent results
- Cursors are opaque strings and should not be parsed

### Mint Address Format
- Mint addresses are case-sensitive
- Must be valid Solana public keys (base58 encoded)
- Fixed length: 44 characters

## Performance Considerations

### Caching
- Ticker data cached for 1 second
- Token metadata cached for 5 minutes
- Historical data cached based on time range

### Query Optimization
- Use smaller time ranges for better performance
- Consider using appropriate intervals for k-line data
- Implement client-side caching for frequently accessed data
