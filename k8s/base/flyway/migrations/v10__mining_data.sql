-- Create table for aligned mining data
CREATE TABLE mining_data (
    -- Core identifying fields
    timestamp TIMESTAMPTZ NOT NULL,
    normalized_symbol VARCHAR(20) NOT NULL,
    binance_symbol VARCHAR(20) NOT NULL,
    okx_symbol VARCHAR(20) NOT NULL,
    
    -- Binance data
    binance_bid_price NUMERIC(30,8) NOT NULL,
    binance_ask_price NUMERIC(30,8) NOT NULL,
    binance_mark_price NUMERIC(30,8) NOT NULL,
    binance_funding_rate NUMERIC(10,8) NOT NULL,
    binance_next_funding_time TIMESTAMPTZ NOT NULL,
    binance_maker_fee NUMERIC(6,5) NOT NULL,
    binance_taker_fee NUMERIC(6,5) NOT NULL,
    
    -- OKX data
    okx_bid_price NUMERIC(30,8) NOT NULL,
    okx_ask_price NUMERIC(30,8) NOT NULL,
    okx_mark_price NUMERIC(30,8) NOT NULL,
    okx_funding_rate NUMERIC(10,8) NOT NULL,
    okx_next_funding_time TIMESTAMPTZ NOT NULL,
    okx_maker_fee NUMERIC(6,5) NOT NULL,
    okx_taker_fee NUMERIC(6,5) NOT NULL,
    
    -- Audit fields
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    
    -- Constraints
    CONSTRAINT mining_data_pkey PRIMARY KEY (timestamp, normalized_symbol)
);

-- Create index for common queries
CREATE INDEX idx_mining_data_lookup 
ON mining_data (normalized_symbol, timestamp DESC);
