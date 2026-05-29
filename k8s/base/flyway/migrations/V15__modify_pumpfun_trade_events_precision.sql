-- Modify numeric columns to use higher precision while maintaining decimal places
ALTER TABLE pumpfun_trade_events
    ALTER COLUMN token_amount TYPE DECIMAL(30,6),
    ALTER COLUMN new_token_balance TYPE DECIMAL(30,6),
    ALTER COLUMN v_tokens_in_bonding_curve TYPE DECIMAL(30,6),
    ALTER COLUMN v_sol_in_bonding_curve TYPE DECIMAL(30,9),
    ALTER COLUMN market_cap_sol TYPE DECIMAL(30,9);

-- Add comment explaining the change
COMMENT ON TABLE pumpfun_trade_events IS 'Trade events table with DECIMAL(30,6) for token amounts and DECIMAL(30,9) for SOL amounts. Modified in V14 to handle larger token quantities while maintaining decimal precision.';

-- Make new_token_balance and bonding_curve_key nullable
ALTER TABLE pumpfun_trade_events
    ALTER COLUMN new_token_balance DROP NOT NULL,
    ALTER COLUMN bonding_curve_key DROP NOT NULL;

-- Add comment explaining nullable fields
COMMENT ON COLUMN pumpfun_trade_events.new_token_balance IS 'New token balance after trade (nullable)';
COMMENT ON COLUMN pumpfun_trade_events.bonding_curve_key IS 'Bonding curve key identifier (nullable)';
