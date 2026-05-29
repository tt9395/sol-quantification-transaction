-- Add realized_rate column to funding_rates table
ALTER TABLE funding_rates
ADD COLUMN realized_rate NUMERIC(10,8);
