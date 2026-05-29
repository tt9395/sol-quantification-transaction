# Position Management & Order Execution Implementation Guide

## Context
Adding position management and order execution capabilities to the existing trading system with initial focus on backtesting:
- Track positions and PnL in memory
- Simulate market order execution with configurable slippage
- Enable TradeServer to make PnL-based trading decisions
- Integrate with existing event-driven architecture
- Designed for backtesting first, with production execution to be implemented later

## Key Components

### Position Manager (`src/position/`)
- Track token positions and PnL using single-entry strategy
- Store positions in-memory with optional persistence
- Update positions based on execution events
- Report position state changes
- Track current prices and calculate PnL

### Order Execution (`src/execution/`)
- Handle market orders only
- Track order status
- Emit execution events
- Integrate with existing signal system

### Event Flow
```
Market Buy Signal -> OrderExecutor (executes market order)
                  -> ExecutionEvent emitted
                  -> Position Manager updates position
                  -> PositionEvent emitted
                  -> TradeServer evaluates PnL vs thresholds
                  -> TradeServer generates sell signal if needed
```

## Implementation Structure

### Directory Organization
```
src/
  position/
    - mod.rs
    - manager.rs
    - position.rs
    - events.rs
  execution/
    - mod.rs
    - executor.rs
    - backtest_executor.rs
    - order.rs
    - events.rs
  repo/
    - traits.rs (add PositionRepository trait)
    - position.rs
    - mock_position.rs
    - noop_position.rs
```

## New Types Required

### Position Types (`src/position/position.rs`)
```rust
pub struct Position {
    pub mint: String,
    pub amount: f64,
    pub entry_price: f64,
    pub current_price: f64,
    pub pnl: f64,  // Single PnL for entire position
}

pub enum PositionEvent {
    PositionUpdated(Position),
}
```

### Position Manager (`src/position/manager.rs`)
```rust
#[async_trait]
pub trait PositionManager: Send + Sync {
    async fn handle_execution(&mut self, event: &ExecutionEvent) -> Result<PositionEvent>;
    async fn get_position(&self, mint: &str) -> Option<Position>;
    async fn update_price(&mut self, mint: &str, price: f64) -> Result<PositionEvent>;
}
```

### Repository Interface (`src/repo/traits.rs`)
```rust
#[async_trait]
pub trait PositionRepository {
    async fn save_position(&mut self, position: &Position) -> Result<()>;
    async fn get_position(&self, mint: &str) -> Result<Option<Position>>;
    async fn get_all_positions(&self) -> Result<Vec<Position>>;
}
```

### Order Types (`src/execution/order.rs`)
```rust
pub struct Order {
    pub mint: String,
    pub amount: f64,  // Positive for buy, negative for sell
    pub price: f64,   // Target/limit price (not used in market orders)
    pub status: OrderStatus,
}

pub enum OrderStatus {
    Pending,
    Filled {
        timestamp: DateTime<Utc>,
        executed_price: f64,  // Actual filled price
    },
    Rejected(String),
}

pub enum ExecutionEvent {
    OrderFilled {
        mint: String,
        amount: f64,
        price: f64,
        timestamp: DateTime<Utc>,
    },
    OrderRejected {
        mint: String,
        reason: String,
    },
}
```

### Order Executor (`src/execution/executor.rs`)
```rust
#[async_trait]
pub trait OrderExecutor: Send + Sync {
    /// Execute a market order and return execution event
    /// Should handle both buy and sell orders based on amount sign
    async fn execute_market_order(&mut self, order: Order) -> Result<ExecutionEvent>;

    /// Update internal state from trade events
    /// Used to track latest prices for execution simulation
    async fn handle_token_trade(&mut self, trade: &TokenTradeEvent) -> Result<()>;
}

/// Backtest-specific executor implementation should:
/// - Track last trade prices for each token
/// - Apply configurable slippage to executions
/// - Simulate market fills using latest prices
/// - Handle both buy and sell orders
/// - Generate appropriate execution events
```

### System Event Updates (`src/domain/system.rs`)
```rust
pub enum SystemEvent {
    Token(TokenEvent),
    Timer(TimerEvent),
    Signal(Signal),
    Position(PositionEvent),
    Execution(ExecutionEvent),
    ForwardMetricsComplete(ForwardMetricsComplete),
}
```

## Integration Points

### TradeServer Responsibilities
- Maintain PositionManager and OrderExecutor instances
- Handle PositionEvents and compare PnL against thresholds
- Generate sell signals based on PnL thresholds
- Route execution events to position manager
- Track position state for trading decisions

### Repository Integration
- All repository interfaces defined in `src/repo/traits.rs`
- Implementations in `src/repo/position.rs`
- Mock implementations for testing in `src/repo/mock_position.rs`
- Optional no-op implementation in `src/repo/noop_position.rs`

## Implementation Notes

### Implementation Tasks

1. Create Position Management Types & Interfaces
   - Create position/position.rs with Position and PositionEvent structs
   - Create position/manager.rs with PositionManager trait
   - Create repo/traits.rs PositionRepository trait
   - Add dummy NoopPositionManager implementation
   - Add position event to SystemEvent enum
   - Should compile after this task

2. Create Order Execution Types & Interfaces
   - Create execution/order.rs with Order, OrderStatus and ExecutionEvent
   - Create execution/executor.rs with OrderExecutor trait
   - Add dummy NoopOrderExecutor implementation
   - Add execution event to SystemEvent enum
   - Should compile after this task

3. Implement Basic Position Manager
   - Create InMemoryPositionManager implementing PositionManager
   - Implement in-memory position tracking with HashMap
   - Add position update logic for handling execution events
   - Add price update functionality
   - Add tests for position calculations and updates

4. Implement Market Order Executor
   - Create BacktestOrderExecutor with price tracking
   - Add slippage configuration
   - Implement token trade event handling
   - Add market order execution with slippage
   - Add tests for price tracking and slippage

5. Integrate Position & Order Management with TradeServer
   - Add PositionManager and OrderExecutor to TradeServer struct
   - Update TradeServer::run() to handle position and execution events
   - Add PnL threshold checking logic
   - Add sell signal generation based on PnL
   - Add integration tests for full trading flow

### Future Enhancements
1. Position persistence
2. Multiple entry/exit strategies
3. Realized vs unrealized PnL tracking
4. Enhanced order validation

## Testing Strategy

1. Unit Tests
   - Position calculations
   - Order execution flow
   - Event handling
   - PnL calculations
   - Price tracking accuracy
   - Slippage calculation correctness
   - Buy vs sell slippage direction
   - Missing price data handling
   - Large order impact simulation

2. Integration Tests
   - Position manager with trade server
   - End-to-end order flow
   - Event propagation
   - Threshold-based selling

3. Backtesting
   - Position tracking accuracy
   - PnL calculations
   - Order execution simulation

## Error Handling

1. Position Errors
   - Invalid position updates
   - Price update failures
   - PnL calculation errors

2. Execution Errors
   - Order validation failures
   - Execution timeouts
   - Market connectivity issues

## Monitoring & Logging

1. Position Metrics
   - Current positions
   - PnL by token
   - Position update events

2. Execution Metrics
   - Order success/failure rates
   - Execution latency
   - Fill prices vs expected
