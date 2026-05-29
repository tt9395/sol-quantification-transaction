# Trade Data HTTP API Documentation

## Overview

The Trade Data HTTP API provides RESTful access to historical trade event data for pump.fun tokens on the Solana blockchain. This API is designed for developers who need to integrate trading data into their applications.

**Base URL**: `https://api-test.alpha.dev/trade-data`

## Authentication

Currently, no authentication is required for API access.

## Endpoints

### Get Trade Events

Retrieves trade events for a specific token within a specified time range.

**Endpoint**: `GET /api/v1/trades/{mint}`

**Path Parameters**:
- `mint` (required) - The Solana token mint address (43-44 character base58 string)

**Query Parameters**:
- `start_time` (required) - Start timestamp in ISO 8601 format (e.g., `2025-06-05T13:40:00Z`)
- `end_time` (required) - End timestamp in ISO 8601 format (e.g., `2025-06-05T13:45:00Z`)
- `limit` (optional) - Maximum number of trades to return (default: 1000, max: 10000)
- `cursor` (optional) - Pagination cursor from previous response for retrieving next page

**Constraints**:
- Maximum time range: 5 days between `start_time` and `end_time`
- `start_time` must be before `end_time`
- All timestamps must be in valid ISO 8601/RFC 3339 format

**Example Request**:
```bash
curl "https://api-test.alpha.dev/trade-data/api/v1/trades/8nx7NiwJTgEkXb1dwpWPFDEGgNhsKfVWtiwo2dJhpump?start_time=2025-06-05T13:40:00Z&end_time=2025-06-05T13:45:00Z&limit=2"
```

**Response Format**:
```json
{
  "data": [
    {
      "mint": "8nx7NiwJTgEkXb1dwpWPFDEGgNhsKfVWtiwo2dJhpump",
      "symbol": "PUMP",
      "price": "0.0001567947",
      "volume": "3179465180749.0000000000",
      "timestamp": "2025-06-05T13:45:00Z",
      "side": "buy",
      "trade_id": "3MdjWE6z9Q9QmypfbpH3Q6PHqZKS6xcdsVVEy2fGLju4GogLrXacBkA9jgaXdTVo1jDuf4MXW55Rjz9EhvfdypQz"
    },
    {
      "mint": "8nx7NiwJTgEkXb1dwpWPFDEGgNhsKfVWtiwo2dJhpump",
      "symbol": "PUMP",
      "price": "0.0001545282",
      "volume": "6564384001758.0000000000",
      "timestamp": "2025-06-05T13:44:59Z",
      "side": "buy",
      "trade_id": "4bq31JVBmT2THuVmKRn5Nv18FvyQwvSGnqjLmWpYEJe61Kwzid5cBjkkHAz9rBr8GT3cFehW9BtptdRNB17BBBfM"
    }
  ],
  "pagination": {
    "next_cursor": "2025-06-05T13:44:59Z",
    "has_more": true
  }
}
```

**Response Fields**:

**Trade Object**:
- `mint` (string) - Token mint address
- `symbol` (string) - Token symbol (currently "PUMP" for all pump.fun tokens)
- `price` (string) - Trade price with 10 decimal precision
- `volume` (string) - Token amount traded with 10 decimal precision
- `timestamp` (string) - Trade timestamp in ISO 8601 format
- `side` (string) - Trade side: "buy", "sell", or "unknown"
- `trade_id` (string) - Unique transaction signature identifier

**Pagination Object** (optional):
- `next_cursor` (string, optional) - Timestamp cursor for retrieving the next page
- `has_more` (boolean) - Whether more data is available beyond the current page

### Health Check

**Endpoint**: `GET /healthcheck`

Returns API service status.

**Response**:
```json
"ok"
```

## Pagination

The API uses cursor-based pagination. To retrieve subsequent pages:

1. Check if `pagination.has_more` is `true` in the response
2. Use the `pagination.next_cursor` value as the `cursor` parameter in your next request
3. Continue until `has_more` is `false` or no pagination object is returned

**Example Pagination Request**:
```bash
curl "https://api-test.alpha.dev/trade-data/api/v1/trades/8nx7NiwJTgEkXb1dwpWPFDEGgNhsKfVWtiwo2dJhpump?start_time=2025-06-05T13:40:00Z&end_time=2025-06-05T13:45:00Z&limit=2&cursor=2025-06-05T13:44:59Z"
```

## Error Handling

The API returns standard HTTP status codes with detailed error information.

**Error Response Format**:
```json
{
  "error": {
    "code": "ERROR_CODE",
    "message": "Human-readable error description"
  }
}
```

**Common Error Codes**:

- **400 Bad Request**:
  - `INVALID_MINT` - Invalid mint address format
  - `INVALID_TIME_RANGE` - Invalid time format or range constraints
  - `INVALID_INTERVAL` - Invalid time interval specification
  - `MISSING_PARAMETER` - Required parameter missing

- **503 Service Unavailable**:
  - `DATABASE_ERROR` - Database connection or query issues

- **500 Internal Server Error**:
  - `INTERNAL_ERROR` - General server errors

**Example Error Response**:
```json
{
  "error": {
    "code": "INVALID_TIME_RANGE",
    "message": "Time range cannot exceed 5 days"
  }
}
```

## Rate Limits

- Maximum time range per request: 5 days
- Maximum records per request: 10,000
- Default records per request: 1,000

## Data Notes

- All price and volume values are returned as strings to preserve precision
- Trades are returned in descending chronological order (newest first)
- The `symbol` field currently returns "PUMP" for all pump.fun tokens
- Trade timestamps reflect when the transaction was processed on the Solana blockchain