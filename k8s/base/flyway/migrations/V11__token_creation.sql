CREATE TABLE token_creation_events (
    id BIGSERIAL PRIMARY KEY,
    signature VARCHAR(100) NOT NULL,
    mint VARCHAR(44) NOT NULL,
    trader_public_key VARCHAR(44) NOT NULL,
    tx_type VARCHAR(20) NOT NULL,
    initial_buy DECIMAL(20, 6) NOT NULL,
    bonding_curve_key VARCHAR(44) NOT NULL,
    v_tokens_in_bonding_curve DECIMAL(20, 6) NOT NULL,
    v_sol_in_bonding_curve DECIMAL(20, 6) NOT NULL,
    market_cap_sol DECIMAL(20, 9) NOT NULL,
    token_name VARCHAR(100) NOT NULL,
    token_symbol VARCHAR(20) NOT NULL,
    uri TEXT NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP,
    -- Composite unique constraint for idempotency
    CONSTRAINT unique_token_creation UNIQUE (signature, mint)
);

-- Create indices
CREATE INDEX idx_token_creation_signature ON token_creation_events(signature);
CREATE INDEX idx_token_creation_mint ON token_creation_events(mint);
