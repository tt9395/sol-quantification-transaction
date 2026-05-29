## Overview

The Trade Data Service is a comprehensive system designed to handle real-time trading data processing, aggregation, and distribution. The system receives real-time trade events, processes them into various time-horizon k-line data, persists historical data, and provides both HTTP API and WebSocket endpoints for data consumption.

This project follows a phased approach, starting with a PoC (v0) that focuses on essential features, then expanding to a full-featured system.

## High-Level Architecture

### System Components

### Component Responsibilities

- **tx-sub**: Subscribes to external trade data sources and publishes to Redis streams
- **ingester**: Consumes trade and k-line events from Redis streams and persists to database
- **trade-aggregator**: Aggregates individual trade events into k-line data across multiple time horizons
- **ws-pusher**: Distributes real-time trade and k-line events to WebSocket subscribers
- **api-server**: Provides HTTP API for historical data retrieval

### Data Flow

1. **Real-time Ingestion**: tx-sub receives trade events and publishes to Redis streams
2. **Parallel Processing**:
    - ingester persists raw trade events to database
    - trade-aggregator consumes trade events and generates k-line data
3. **K-line Distribution**: Aggregated k-line events are published to Redis streams
4. **Data Persistence**: ingester also persists k-line events to database
5. **Real-time Distribution**: ws-pusher streams both trade and k-line events to WebSocket clients
6. **Historical Access**: api-server provides HTTP endpoints for historical data queries

# PoC Milestones

## Milestone 1: Frontend Integration Services

**Goal**: Develop real WebSocket and API services with initial mock implementations

**Checkpoint:** Saturday, 5/30

### Deliverables:

- **ws-pusher service**: Complete WebSocket server with proper connection handling and real interfaces
- **api-server**: HTTP endpoints for historical data with the final API contract
- **Internal mock data layer**: Temporary mock data providers that will be replaced later
- **Basic monitoring**: Health check endpoints and initial metrics collection

### Implementation Strategy:

- Build the services with their complete interfaces and proper architecture
- Use temporary mock data providers internally that simulate the real data flow
- Design the internal interfaces to be replaceable as real implementations become available
- Implement proper error handling, connection management and request validation

### Acceptance Criteria:

- Frontend can connect to WebSocket endpoint with the final interface contract
- HTTP API provides all required endpoints with the final request/response format
- Services handle edge cases properly (disconnections, malformed requests, etc.)
- Services have health check endpoints and basic observability

## Milestone 2: Redis Stream Foundation

**Goal**: Establish Redis streams infrastructure for real-time data flow

### Deliverables:

- **tx-sub enhancement**: Add Redis stream publishing capability alongside existing Redis list writes
- **Stream structure**: Define stream naming and message format
- **Consumer group setup**: Configure consumer groups for reliable message processing

### Acceptance Criteria:

- tx-sub publishes trade events to Redis streams
- Multiple consumers can process events reliably
- Events maintain JSON format with required fields (symbol, price, volume, timestamp)
- Basic consumer group acknowledgment works

## Milestone 3: Trade Aggregator Core

**Goal**: Implement basic 1-second k-line aggregation

### Deliverables:

- **Simple aggregator service**: Subscribe to trade events from Redis stream, aggregate into 1s k-lines
- **Basic aggregation logic**: OHLCV calculation for 1-second windows
- **K-line event publishing**: Publish to `klines:{symbol}` Redis stream
- **Memory-based windowing**: Use simple in-memory data structures (no complex streaming frameworks)

### Simplifications:

- Only 1-second bars (no 1m, 5m, 1h, etc.)
- No late event handling
- Basic error handling

### Acceptance Criteria:

- Aggregator consumes trade events and produces 1s k-line events
- K-line events published to Redis streams with OHLCV data
- K-line events persisted to ClickHouse via ingester
- Service handles basic restart scenarios

## Milestone 4: Data Query & End-to-End Integration

**Goal**: Replace mock implementations with real data sources

### Deliverables:

- **Ingester enhancement**: Subscribe to k-line Redis streams and persist to ClickHouse
- **Replace mock implementations**: Switch ws-pusher and api-server to use real data sources
- **ClickHouse schema**: Extend existing schema for k-line data storage
- **Integration testing**: End-to-end data flow verification

### Implementation Strategy:

- Replace the internal mock data providers with real connections to Redis streams
- Update the data access layer in api-server to query ClickHouse instead of generating mock data
- Connect ws-pusher to real Redis streams while maintaining the same external interface
- Ensure seamless transition for frontend consumers as the backend implementation changes

### Acceptance Criteria:

- WebSocket clients receive real-time trade and k-line events with no interface changes
- HTTP API returns real historical trade and k-line data with the same response format
- Complete data flow: tx-sub → aggregator → persistence → API/WebSocket
- All services have health check endpoints and proper monitoring
- Comprehensive integration tests pass
