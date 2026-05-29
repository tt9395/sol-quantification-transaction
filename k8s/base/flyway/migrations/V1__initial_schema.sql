-- Enable TimescaleDB extension if needed for better time-series performance
-- CREATE EXTENSION IF NOT EXISTS timescaledb;

-- Custom types for better data integrity
CREATE TYPE exchange_name AS ENUM ('BINANCE', 'OKX', 'BYBIT', 'DERIBIT');

-- Common columns for all tables
CREATE TABLE base_table (
    id BIGSERIAL PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- Funding rates table
CREATE TABLE funding_rates (
    symbol VARCHAR(20) NOT NULL,
    exchange exchange_name NOT NULL,
    timestamp TIMESTAMPTZ NOT NULL,
    funding_rate NUMERIC(10,8) NOT NULL,
    next_funding_time TIMESTAMPTZ,
    predicted_rate NUMERIC(10,8),
    LIKE base_table INCLUDING ALL,
    CONSTRAINT funding_rates_unique UNIQUE (symbol, exchange, timestamp)
);

-- Instrument details
CREATE TABLE future_instruments (
    symbol VARCHAR(20) NOT NULL,
    exchange exchange_name NOT NULL,
    date DATE NOT NULL,
    trading_volume NUMERIC(30,8) NOT NULL,
    open_interest NUMERIC(30,8),
    contract_size NUMERIC(20,8),
    tick_size NUMERIC(20,8),
    maker_fee NUMERIC(6,5),
    taker_fee NUMERIC(6,5),
    is_active BOOLEAN DEFAULT true,
    LIKE base_table INCLUDING ALL,
    CONSTRAINT future_instruments_unique UNIQUE (symbol, exchange, date)
);

-- Market data with improved numeric precision
CREATE TABLE market_data_1m (
    symbol VARCHAR(20) NOT NULL,
    exchange exchange_name NOT NULL,
    timestamp TIMESTAMPTZ NOT NULL,
    bid_price NUMERIC(30,8) NOT NULL,
    ask_price NUMERIC(30,8) NOT NULL,
    bid_size NUMERIC(30,8),
    ask_size NUMERIC(30,8),
    LIKE base_table INCLUDING ALL,
    CONSTRAINT market_data_unique UNIQUE (symbol, exchange, timestamp)
);

-- Add computed columns using a view for better performance
CREATE MATERIALIZED VIEW market_data_derived AS
SELECT 
    *,
    (bid_price + ask_price) / 2 AS mid_price,
    (ask_price - bid_price) AS spread
FROM market_data_1m;

-- Arbitrage opportunities tracking
CREATE TABLE arbitrage_opportunities (
    long_exchange exchange_name,
    short_exchange exchange_name,
    symbol VARCHAR(20),
    funding_rate_diff NUMERIC(10,8),
    spread NUMERIC(30,8),
    timestamp TIMESTAMPTZ,
    opportunity_score NUMERIC(10,4),
    LIKE base_table INCLUDING ALL,
    CONSTRAINT exchange_pair_check CHECK (long_exchange <> short_exchange)
);

-- Trade journal
CREATE TABLE arbitrage_trades (
    symbol VARCHAR(20),
    long_exchange exchange_name,
    short_exchange exchange_name,
    entry_timestamp TIMESTAMPTZ,
    exit_timestamp TIMESTAMPTZ,
    entry_spread NUMERIC(30,8),
    exit_spread NUMERIC(30,8),
    funding_collected NUMERIC(30,8),
    pnl NUMERIC(30,8),
    LIKE base_table INCLUDING ALL,
    CONSTRAINT exchange_pair_trade_check CHECK (long_exchange <> short_exchange)
);

-- Create hypertable if using TimescaleDB
-- SELECT create_hypertable('market_data_1m', 'timestamp');
-- SELECT create_hypertable('funding_rates', 'timestamp');

-- Indexes for better query performance
CREATE INDEX idx_funding_rates_lookup 
    ON funding_rates (symbol, exchange, timestamp DESC);

CREATE INDEX idx_future_instruments_lookup 
    ON future_instruments (symbol, exchange, date DESC);

CREATE INDEX idx_market_data_lookup 
    ON market_data_1m (symbol, exchange, timestamp DESC);

-- Trigger for updating updated_at timestamp
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = CURRENT_TIMESTAMP;
    RETURN NEW;
END;
$$ language 'plpgsql';

-- Apply trigger to all tables
CREATE TRIGGER update_funding_rates_updated_at
    BEFORE UPDATE ON funding_rates
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_future_instruments_updated_at
    BEFORE UPDATE ON future_instruments
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_market_data_1m_updated_at
    BEFORE UPDATE ON market_data_1m
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_arbitrage_opportunities_updated_at
    BEFORE UPDATE ON arbitrage_opportunities
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

CREATE TRIGGER update_arbitrage_trades_updated_at
    BEFORE UPDATE ON arbitrage_trades
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();
