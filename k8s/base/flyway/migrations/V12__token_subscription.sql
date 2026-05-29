-- Token subscriptions table to track active trade event subscriptions
CREATE TABLE token_subscriptions (
    -- Primary identifier for the token
    mint VARCHAR(44) PRIMARY KEY,
    
    -- Current subscription status
    status VARCHAR(20) NOT NULL CHECK (status IN ('active', 'expired')),
    
    -- Standard audit timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW()
);

-- Create index on status for faster filtering
CREATE INDEX idx_token_subscriptions_status ON token_subscriptions(status);

-- Create index on created_at for time-based queries
CREATE INDEX idx_token_subscriptions_created_at ON token_subscriptions(created_at);

