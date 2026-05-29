CREATE TABLE token_selections (
    id SERIAL PRIMARY KEY,
    mint TEXT NOT NULL,
    symbol TEXT NOT NULL,
    analysis_completion_time TIMESTAMP WITH TIME ZONE NOT NULL,
    pattern_detection_time TIMESTAMP WITH TIME ZONE NOT NULL,
    signal_generation_time TIMESTAMP WITH TIME ZONE NOT NULL,
    
    -- Analysis features
    early_buy_ratio DOUBLE PRECISION NOT NULL,
    early_sell_ratio DOUBLE PRECISION NOT NULL, 
    early_buy_total DOUBLE PRECISION NOT NULL,
    observation_buy_total DOUBLE PRECISION NOT NULL,
    early_sell_total DOUBLE PRECISION NOT NULL,
    observation_sell_total DOUBLE PRECISION NOT NULL,
    num_holders INTEGER NOT NULL,
    early_window_seconds INTEGER NOT NULL,
    observation_window_seconds INTEGER NOT NULL,
    
    -- Selection features
    price DOUBLE PRECISION NOT NULL,
    passed_filter BOOLEAN NOT NULL,
    
    -- Forward metrics outcomes
    max_return_5m DOUBLE PRECISION,
    max_return_15m DOUBLE PRECISION,
    max_return_30m DOUBLE PRECISION,
    time_to_20pct_seconds INTEGER,
    time_to_50pct_seconds INTEGER,
    time_to_100pct_seconds INTEGER,
    time_to_2x_seconds INTEGER,
    time_to_5x_seconds INTEGER,
    time_to_10x_seconds INTEGER
);

-- Indexes for querying by mint/symbol
CREATE INDEX idx_token_selections_mint ON token_selections(mint);
CREATE INDEX idx_token_selections_symbol ON token_selections(symbol);

-- Indexes for time-based queries
CREATE INDEX idx_token_selections_analysis_time ON token_selections(analysis_completion_time);
CREATE INDEX idx_token_selections_pattern_time ON token_selections(pattern_detection_time);
CREATE INDEX idx_token_selections_signal_time ON token_selections(signal_generation_time);

-- Index for filtering
CREATE INDEX idx_token_selections_passed_filter ON token_selections(passed_filter);

-- Comments for clarity
COMMENT ON TABLE token_selections IS 'Stores token selection signals and their outcomes for ML model training';
COMMENT ON COLUMN token_selections.analysis_completion_time IS 'When token analysis completed after observation window';
COMMENT ON COLUMN token_selections.pattern_detection_time IS 'When trading pattern was first detected for the symbol';
COMMENT ON COLUMN token_selections.signal_generation_time IS 'When final selection signal was generated';
