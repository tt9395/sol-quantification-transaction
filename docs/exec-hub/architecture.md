# Trading Server Architecture

## Overview

This document outlines the high-level architecture of an event-driven trading server that supports both backtesting and live trading modes. The system follows Domain-Driven Design (DDD) principles and is implemented in Rust.

## System Context

The trading server operates as an event-driven system that:
- Processes market data and trading signals
- Manages positions and risk
- Executes trades through various venues
- Supports both backtesting and live trading modes

## Core Components

### Trading Server
- Acts as the central orchestrator
- Maintains the main event loop
- Coordinates communication between all components
- Manages system state and lifecycle

### Event Coordinator
- Aggregates events from multiple sources (market data, signals, timer events)
- Orders events in logical sequence
- Injects timer events for periodic calculations
- Ensures consistent event processing in both backtest and live modes

### Signal Generator
- Processes market data to generate trading signals
- Implements trading strategies
- Emits signal events when trading opportunities are identified

### Execution Gateway
- Handles order execution through trading venues
- Manages order lifecycle (submission, amendments, cancellations)
- Provides execution status updates
- Abstracts venue-specific details

### Position Manager
Primary responsibilities:
- Tracks current positions across all instruments
- Updates positions based on fills and executions
- Provides position queries and analytics
- Maintains position history
- Handles position reconciliation

### Risk Manager
Primary responsibilities:
- Enforces position limits and risk thresholds
- Validates orders against risk parameters
- Monitors exposure and leverage
- Implements circuit breakers
- Provides risk metrics

## Control Flow

1. Event Processing:
   - Event Coordinator receives and sequences events
   - Trading Server processes events in order

2. Signal Generation:
   - Signal Generator processes market data
   - Generates trading signals based on strategies
   - Emits signal events to Trading Server

3. Order Flow:
   ```
   Signal Event
   → Position Manager (check current position)
   → Risk Manager (validate order)
   → Execution Gateway (submit order)
   → Position Manager (update on fill)
   → Risk Manager (update exposure)
   ```

4. Risk Management Flow:
   - Continuous monitoring of positions and exposure
   - Pre-trade validation of all orders
   - Circuit breaker triggers when thresholds exceeded
   - Position Manager and Risk Manager work together to:
     - Validate position changes
     - Track exposure
     - Enforce limits
     - Monitor risk metrics

## Key Interactions

### Position Manager ↔ Risk Manager
- Position Manager provides current positions to Risk Manager
- Risk Manager validates position changes against limits
- Both components maintain consistent view of exposure
- Risk Manager can trigger position reduction when limits exceeded

### Trading Server ↔ Position/Risk Managers
- Trading Server coordinates all position updates
- Ensures atomic updates to position and risk state
- Maintains consistency between components
- Handles error conditions and rollbacks

## Event Flow Sequence

1. Market Data/Signal → Trading Server
2. Trading Server → Position Manager (position check)
3. Trading Server → Risk Manager (validation)
4. Trading Server → Execution Gateway (if validated)
5. Execution Gateway → Trading Server (fill updates)
6. Trading Server → Position Manager (position update)
7. Trading Server → Risk Manager (exposure update)
