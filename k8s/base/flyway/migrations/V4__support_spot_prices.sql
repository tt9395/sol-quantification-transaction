-- Add market type enum
CREATE TYPE market_type AS ENUM ('SPOT', 'PERPETUAL');

-- Modify future_instruments table to support both perpetual and spot
ALTER TABLE future_instruments RENAME TO instruments;
ALTER TABLE instruments 
    ADD COLUMN market_type market_type NOT NULL DEFAULT 'PERPETUAL',
    -- Some columns only applicable to futures
    ALTER COLUMN contract_size DROP NOT NULL,
    ALTER COLUMN tick_size DROP NOT NULL;

-- Update the unique constraint
ALTER TABLE instruments 
    DROP CONSTRAINT future_instruments_unique,
    ADD CONSTRAINT instruments_unique UNIQUE (symbol, exchange, date, market_type);

-- Modify market_data_1m to support both types
ALTER TABLE market_data_1m
    ADD COLUMN market_type market_type NOT NULL DEFAULT 'PERPETUAL';

-- Update the unique constraint
ALTER TABLE market_data_1m
    DROP CONSTRAINT market_data_unique,
    ADD CONSTRAINT market_data_unique UNIQUE (symbol, exchange, timestamp, market_type);

-- Update derived view
DROP MATERIALIZED VIEW market_data_derived;
CREATE MATERIALIZED VIEW market_data_derived AS
SELECT 
    *,
    (bid_price + ask_price) / 2 AS mid_price,
    (ask_price - bid_price) AS spread,
    CASE 
        WHEN market_type = 'PERPETUAL' THEN 'PERP'
        ELSE 'SPOT'
    END || '_' || symbol AS extended_symbol
FROM market_data_1m;

-- Add new index for market type queries
CREATE INDEX idx_market_data_type 
    ON market_data_1m (market_type, symbol, exchange, timestamp DESC);

CREATE INDEX idx_instruments_type
    ON instruments (market_type, symbol, exchange, date DESC);
