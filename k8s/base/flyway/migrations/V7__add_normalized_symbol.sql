-- Add normalized_symbol column to arbitrage tables
ALTER TABLE arbitrage_opportunities ADD COLUMN normalized_symbol VARCHAR(20);
ALTER TABLE arbitrage_trades ADD COLUMN normalized_symbol VARCHAR(20);

-- Create indexes on normalized_symbol for arbitrage tables
CREATE INDEX idx_arbitrage_opportunities_normalized_symbol 
    ON arbitrage_opportunities (normalized_symbol);

CREATE INDEX idx_arbitrage_trades_normalized_symbol 
    ON arbitrage_trades (normalized_symbol);
