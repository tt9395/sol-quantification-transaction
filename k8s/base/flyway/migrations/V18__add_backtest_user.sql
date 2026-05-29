-- Create backtest user if it doesn't exist
DO $$ 
BEGIN
    IF NOT EXISTS (SELECT FROM pg_user WHERE usename = 'backtest') THEN
        CREATE USER backtest WITH PASSWORD 'backtest';
    END IF;
END
$$;

-- Grant CONNECT on database
GRANT CONNECT ON DATABASE ops_core TO backtest;

-- Grant USAGE on schema
GRANT USAGE ON SCHEMA public TO backtest;

-- Grant SELECT on all existing tables
GRANT SELECT ON ALL TABLES IN SCHEMA public TO backtest;

-- Grant SELECT on future tables
ALTER DEFAULT PRIVILEGES IN SCHEMA public 
GRANT SELECT ON TABLES TO backtest;

-- Grant SELECT on all views and materialized views
GRANT SELECT ON ALL TABLES IN SCHEMA public TO backtest;
