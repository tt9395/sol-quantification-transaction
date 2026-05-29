ALTER TABLE token_selections
    ADD COLUMN metrics_updated_at TIMESTAMP WITH TIME ZONE;

COMMENT ON COLUMN token_selections.metrics_updated_at 
    IS 'Timestamp when forward metrics were last updated for this selection';
