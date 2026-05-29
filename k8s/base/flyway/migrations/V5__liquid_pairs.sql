-- Create materialized view for cross-exchange liquid pairs
CREATE MATERIALIZED VIEW cross_exchange_liquid_pairs AS
WITH latest_date AS (
    SELECT MAX(date) as max_date 
    FROM instruments 
    WHERE market_type = 'PERPETUAL'
)
SELECT 
    i1.normalized_symbol,
    i1.symbol as binance_symbol,
    i2.symbol as okx_symbol,
    i1.trading_volume as binance_volume,
    i2.trading_volume as okx_volume,
    i1.maker_fee as binance_maker_fee,
    i1.taker_fee as binance_taker_fee,
    i2.maker_fee as okx_maker_fee,
    i2.taker_fee as okx_taker_fee,
    i1.date,
    i1.contract_size as binance_contract_size,
    i2.contract_size as okx_contract_size,
    i1.tick_size as binance_tick_size,
    i2.tick_size as okx_tick_size
FROM instruments i1
JOIN instruments i2 
    ON i1.normalized_symbol = i2.normalized_symbol
    AND i1.date = i2.date
    AND i1.market_type = i2.market_type
JOIN latest_date ld 
    ON i1.date = ld.max_date
WHERE i1.market_type = 'PERPETUAL'
    AND i1.exchange = 'BINANCE'
    AND i2.exchange = 'OKX'
    AND i1.is_active = true
    AND i2.is_active = true
    AND i1.trading_volume >= 1000000
    AND i2.trading_volume >= 1000000;

-- Create indexes for common query patterns
CREATE UNIQUE INDEX idx_cross_exchange_pairs_symbol 
ON cross_exchange_liquid_pairs (normalized_symbol);

CREATE INDEX idx_cross_exchange_pairs_volume 
ON cross_exchange_liquid_pairs (binance_volume, okx_volume);

-- Function to refresh the materialized view
CREATE OR REPLACE FUNCTION refresh_cross_exchange_liquid_pairs()
RETURNS void AS $$
BEGIN
    REFRESH MATERIALIZED VIEW CONCURRENTLY cross_exchange_liquid_pairs;
END;
$$ LANGUAGE plpgsql;

-- Example query to use the view
COMMENT ON MATERIALIZED VIEW cross_exchange_liquid_pairs IS 
'Pairs of perpetual contracts with good liquidity (>$1M) on both Binance and OKX.
Example usage:
SELECT * FROM cross_exchange_liquid_pairs ORDER BY LEAST(binance_volume, okx_volume) DESC;';
