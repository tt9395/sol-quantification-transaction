-- Add mark_price column to funding_rates table
ALTER TABLE funding_rates 
ADD COLUMN mark_price NUMERIC(30,8);

-- Update index to include new column if needed
DROP INDEX IF EXISTS idx_funding_rates_lookup;
CREATE INDEX idx_funding_rates_lookup 
    ON funding_rates (symbol, exchange, timestamp DESC, mark_price);
