# Trade Server Refactoring Plan

## High-Level Changes
The refactoring will focus on:
1. Separating concerns by moving logic into dedicated modules
2. Creating clear interfaces between components
3. Improving testability through dependency injection
4. Making the codebase more maintainable and extensible
5. Preserving existing functionality while improving structure

Key architectural changes:
- Move CLI parsing and configuration into dedicated modules
- Extract mode-specific logic into separate implementations
- Create builder patterns for complex object construction
- Implement proper dependency injection
- Add integration testing infrastructure

## New Files to Create
The refactoring will create these new files:
1. `src/config/` - CLI configuration and parsing
   - `mod.rs` - Main config module
   - `cli.rs` - CLI struct definitions
   - `from_config.rs` - Conversion logic

2. `src/modes/` - Trading mode implementations
   - `mod.rs` - Mode trait and factory
   - `live.rs` - Live trading implementation
   - `backtest.rs` - Backtest implementation

3. `src/notifier/builder.rs` - Notification system builder

4. `src/signal/factory.rs` - Signal generator factory

5. `src/server/builder.rs` - Trade server builder

6. `src/metrics/manager.rs` - Metrics manager

7. `tests/integration/` - Integration tests
   - `mod.rs` - Test module
   - `mode_tests.rs` - Mode switching tests
   - `notification_tests.rs` - Notification tests
   - `signal_tests.rs` - Signal generation tests
   - `server_tests.rs` - Server assembly tests

## Refactoring Tasks

### Task 1: Create CLI Configuration Module
- Create `src/config/mod.rs` with CLI structs and parsing
- Move Cli and Commands enums from main.rs
- Add From impls for internal config types
- Verification: CLI parsing tests pass

## Task 2: Create Mode Implementations
- Create `src/modes/mod.rs` with TradeMode trait
- Implement LiveMode in `src/modes/live.rs`
- Implement BacktestMode in `src/modes/backtest.rs`
- Move run_live_mode and run_backtest_mode logic
- Verification: Modes can be instantiated and run

## Task 3: Create Notification Builder
- Create `src/notifier/builder.rs`
- Implement NotificationBuilder trait
- Handle Telegram/Console notifier selection
- Configure notification registry
- Verification: Notification system can be built

## Task 4: Create Signal Generator Factory
- Create `src/signal/factory.rs`
- Implement SignalGeneratorFactory trait
- Handle creation of signal generators
- Verification: Signal generators can be created

## Task 5: Create Trade Server Builder
- Create `src/server/builder.rs`
- Implement TradeServerBuilder trait
- Handle assembly of trade server components
- Verification: Trade server can be built

## Task 6: Create Metrics Manager
- Create `src/metrics/manager.rs`
- Implement MetricsManager trait
- Handle forward metrics configuration
- Verification: Metrics system can be configured

## Task 7: Refactor Main Entry Point
- Simplify `src/main.rs` to:
  - Setup logging
  - Parse CLI
  - Select mode
  - Run selected mode
- Verification: Main file compiles and runs

## Task 8: Add Integration Tests
- Create integration tests for:
  - Mode switching
  - Notification system
  - Signal generation
  - Trade server assembly
- Verification: Integration tests pass

## Task 9: Documentation and Cleanup
- Add module-level documentation
- Ensure consistent error handling
- Verify all components follow Rust best practices
- Verification: Code compiles with all warnings enabled
