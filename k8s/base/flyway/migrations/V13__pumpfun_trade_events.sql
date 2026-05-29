-- Trade events table to store token trading activity
CREATE TABLE pumpfun_trade_events (
    -- Primary identifier for the trade event
    id BIGSERIAL PRIMARY KEY,
    
    -- Transaction signature (unique per transaction)
    signature VARCHAR(100) NOT NULL UNIQUE,
    
    -- Token and trader information
    mint VARCHAR(44) NOT NULL,
    trader_public_key VARCHAR(44) NOT NULL,
    
    -- Transaction type (buy, sell, etc)
    tx_type VARCHAR(20) NOT NULL,
    
    -- Token amounts and balances
    token_amount DECIMAL(20, 6) NOT NULL,
    new_token_balance DECIMAL(20, 6) NOT NULL,
    
    -- Bonding curve information
    bonding_curve_key VARCHAR(44) NOT NULL,
    v_tokens_in_bonding_curve DECIMAL(20, 6) NOT NULL,
    v_sol_in_bonding_curve DECIMAL(20, 9) NOT NULL,
    
    -- Market metrics
    market_cap_sol DECIMAL(20, 9) NOT NULL,
    
    -- Timestamp for when the event was recorded
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
);

-- Create indices for common query patterns
CREATE INDEX idx_pumpfun_trade_events_mint ON pumpfun_trade_events(mint);
CREATE INDEX idx_pumpfun_trade_events_trader ON pumpfun_trade_events(trader_public_key);
CREATE INDEX idx_pumpfun_trade_events_created_at ON pumpfun_trade_events(created_at);
CREATE INDEX idx_pumpfun_trade_events_tx_type ON pumpfun_trade_events(tx_type);
