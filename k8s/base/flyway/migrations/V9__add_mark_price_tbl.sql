-- Create mark price table
CREATE TABLE mark_prices (
    symbol VARCHAR(20) NOT NULL,
    normalized_symbol VARCHAR(20),
    exchange exchange_name NOT NULL,
    market_type market_type NOT NULL DEFAULT 'PERPETUAL',
    timestamp TIMESTAMPTZ NOT NULL,
    mark_price NUMERIC(30,8) NOT NULL,
    LIKE base_table INCLUDING ALL,
    CONSTRAINT mark_prices_unique UNIQUE (symbol, exchange, timestamp, market_type)
);

-- Create indexes for common query patterns
CREATE INDEX idx_mark_prices_lookup 
    ON mark_prices (symbol, exchange, timestamp DESC);

CREATE INDEX idx_mark_prices_normalized
    ON mark_prices (normalized_symbol, timestamp DESC);

-- Add trigger for updated_at
CREATE TRIGGER update_mark_prices_updated_at
    BEFORE UPDATE ON mark_prices
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

-- Remove mark_price from funding_rates
ALTER TABLE funding_rates 
DROP COLUMN mark_price;

-- Create view to combine funding rates with mark prices
CREATE MATERIALIZED VIEW funding_rates_with_mark_prices AS
SELECT 
    f.*,
    mp.mark_price
FROM funding_rates f
LEFT JOIN mark_prices mp ON 
    f.symbol = mp.symbol 
    AND f.exchange = mp.exchange
    AND f.timestamp = mp.timestamp;

-- Create index on the materialized view
CREATE UNIQUE INDEX idx_funding_rates_with_mark_prices
ON funding_rates_with_mark_prices (symbol, exchange, timestamp);

-- Function to refresh the materialized view
CREATE OR REPLACE FUNCTION refresh_funding_rates_with_mark_prices()
RETURNS void AS $$
BEGIN
    REFRESH MATERIALIZED VIEW CONCURRENTLY funding_rates_with_mark_prices;
END;
$$ LANGUAGE plpgsql;
