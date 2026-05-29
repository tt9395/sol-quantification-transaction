# Database Design

## Infrastructure

### Common Components
- Base table structure with audit columns (id, created_at, updated_at)
- Automated timestamp management via triggers
- Custom types for data integrity:
  - exchange_name ENUM ('BINANCE', 'OKX', 'BYBIT', 'DERIBIT')
  - market_type ENUM ('SPOT', 'PERPETUAL')

### Performance Optimizations
- Materialized views for derived metrics
- Specialized indexes for time-series queries
- Support for TimescaleDB extension (optional)
- Optimized index strategies for frequent query patterns

## Core Tables

### funding_rates
Tracks funding rates across exchanges for arbitrage opportunity identification.

Key fields:
- Symbol and normalized_symbol
- Exchange identifier
- Timestamp
- Funding rate
- Next funding time
- Predicted rate
- Realized rate
- Unique constraint on (symbol, exchange, timestamp)

### instruments (formerly future_instruments)
Maintains instrument metadata for both perpetual and spot markets.

Key fields:
- Symbol and normalized_symbol
- Exchange details
- Market type (SPOT/PERPETUAL)
- Trading date
- Volume and open interest
- Contract specifications (optional for spot)
- Fee structures
- Activity status
- Unique constraint on (symbol, exchange, date, market_type)

### market_data_1m
High-frequency price data for spread analysis and execution.

Key fields:
- Symbol and normalized_symbol
- Market type (SPOT/PERPETUAL)
- Exchange identifier
- Timestamp
- Bid/ask prices and sizes
- Unique constraint on (symbol, exchange, timestamp, market_type)

### mark_prices
Dedicated table for mark price tracking.

Key fields:
- Symbol and normalized_symbol
- Exchange identifier
- Market type
- Timestamp
- Mark price
- Unique constraint on (symbol, exchange, timestamp, market_type)

### mining_data
Consolidated table for aligned arbitrage mining data.

Key fields:
- Timestamp
- Normalized symbol
- Exchange-specific symbols (Binance/OKX)
- Price data (bid, ask, mark) for each exchange
- Funding rates and next funding times
- Fee structures
- Primary key on (timestamp, normalized_symbol)

## Materialized Views

### market_data_derived
Computed metrics for efficient analysis.

Key fields:
- All fields from market_data_1m
- Mid price calculation
- Spread computation
- Extended symbol format (PERP_/SPOT_ prefix)

### cross_exchange_liquid_pairs
Current liquid pairs available for trading.

Key fields:
- Normalized symbol
- Exchange-specific symbols
- Trading volumes
- Fee structures
- Contract specifications
- Filters for active pairs with >$1M volume

### cross_exchange_liquid_pairs_hist
Historical record of liquid trading pairs.

Similar structure to cross_exchange_liquid_pairs but maintains historical data.

### funding_rates_with_mark_prices
Combines funding rates with corresponding mark prices.

Key fields:
- All funding_rate fields
- Associated mark price data

## Supporting Tables

### arbitrage_opportunities
Records identified arbitrage opportunities for analysis.

Key fields:
- Exchange pairs
- Symbol
- Funding rate differential
- Spread information
- Opportunity scoring
- Timestamp
- Exchange pair validation check

### arbitrage_trades
Journal of executed trades and their outcomes.

Key fields:
- Symbol
- Exchange pairs
- Entry/exit timestamps
- Spread metrics
- Funding collected
- PnL metrics
- Exchange pair validation check

## Design Considerations

### Time-Series Optimization
- Optimized for time-series data with TimescaleDB support
- Efficient partitioning strategies
- Specialized indexes for temporal queries

### Real-time Processing
- Supports high-frequency updates
- Optimized for real-time inserts
- Maintains data consistency

### Data Normalization
- Consistent symbol normalization across exchanges
- Market type separation (SPOT/PERPETUAL)
- Standardized price and volume tracking

### Performance
- Strategic index placement
- Materialized views for computed metrics
- Optimized for common query patterns
- Supports both OLTP and OLAP workloads

### Data Integrity
- Strict constraint management
- Complete audit trails
- Cross-exchange validation
- Null value handling

### Extensibility
- Modular design for new exchanges
- Support for multiple market types
- Flexible for strategy evolution
- Enhanced monitoring capabilities

### Historical Analysis
- Comprehensive historical data retention
- Efficient querying capabilities
- Supports backtesting functionality
- Time-based data aggregation
