-- Add normalized_symbol column to base tables
ALTER TABLE funding_rates ADD COLUMN normalized_symbol VARCHAR(20);
ALTER TABLE future_instruments ADD COLUMN normalized_symbol VARCHAR(20);
ALTER TABLE market_data_1m ADD COLUMN normalized_symbol VARCHAR(20);

-- Create indexes on normalized_symbol
CREATE INDEX idx_funding_rates_normalized_symbol 
    ON funding_rates (normalized_symbol);

CREATE INDEX idx_future_instruments_normalized_symbol 
    ON future_instruments (normalized_symbol);

CREATE INDEX idx_market_data_1m_normalized_symbol 
    ON market_data_1m (normalized_symbol);
