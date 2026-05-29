import pandas as pd
import psycopg2
from psycopg2.extras import execute_values
from datetime import datetime, timedelta
import logging

# Note: this analysis doesn't work because market data doesn't have real bid and ask price.

# Set up logging
logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')
logger = logging.getLogger(__name__)

def get_db_connection():
    """Create database connection"""
    return psycopg2.connect(
        dbname="ops_core",
        user="postgres",
        password="postgres",
        host="oracle",
        port="30432",
    )

def create_temp_table(conn):
    """Create temporary table for spread analysis results with absolute values"""
    with conn.cursor() as cur:
        cur.execute("""
            CREATE TABLE IF NOT EXISTS tmp_spread_analysis (
                date DATE NOT NULL,
                normalized_symbol VARCHAR(20) NOT NULL,
                exchange exchange_name NOT NULL,
                symbol VARCHAR(20) NOT NULL,
                
                -- Relative spread statistics (as percentages)
                median_spread_rate NUMERIC(10,8),
                spread_rate_std NUMERIC(10,8),
                spread_rate_25th NUMERIC(10,8),
                spread_rate_75th NUMERIC(10,8),
                
                -- Absolute spread statistics
                median_spread_abs NUMERIC(30,8),
                spread_abs_std NUMERIC(30,8),
                spread_abs_25th NUMERIC(30,8),
                spread_abs_75th NUMERIC(30,8),
                
                -- Price context
                median_mid_price NUMERIC(30,8),
                
                -- Metadata
                sample_count INTEGER,
                created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY (date, normalized_symbol, exchange)
            )
        """)
        conn.commit()

def get_market_data(conn, start_date, end_date):
    """Fetch market data for analysis"""
    query = """
        SELECT 
            m.timestamp,
            m.normalized_symbol,
            m.exchange,
            m.symbol,
            m.bid_price,
            m.ask_price
        FROM market_data_1m m
        JOIN cross_exchange_liquid_pairs p 
            ON m.normalized_symbol = p.normalized_symbol
        WHERE m.timestamp >= %s 
            AND m.timestamp < %s
            AND m.market_type = 'PERPETUAL'
    """
    
    logger.info(f"Fetching market data from {start_date} to {end_date}")
    return pd.read_sql_query(
        query, 
        conn, 
        params=(start_date, end_date),
        parse_dates=['timestamp']
    )

def calculate_spread_stats(df):
    """Calculate both relative and absolute spread statistics"""
    try:
        # Calculate spreads
        df['spread_abs'] = df['ask_price'] - df['bid_price']
        df['mid_price'] = (df['ask_price'] + df['bid_price']) / 2
        df['spread_rate'] = df['spread_abs'] / df['mid_price']
        
        # Group by date, symbol and exchange
        grouped = df.groupby([
            df['timestamp'].dt.date,
            'normalized_symbol',
            'exchange',
            'symbol'
        ])
        
        # Calculate statistics using named aggregations
        stats = grouped.agg(
            median_spread_rate=('spread_rate', 'median'),
            spread_rate_std=('spread_rate', 'std'),
            spread_rate_25th=('spread_rate', lambda x: x.quantile(0.25)),
            spread_rate_75th=('spread_rate', lambda x: x.quantile(0.75)),
            median_spread_abs=('spread_abs', 'median'),
            spread_abs_std=('spread_abs', 'std'),
            spread_abs_25th=('spread_abs', lambda x: x.quantile(0.25)),
            spread_abs_75th=('spread_abs', lambda x: x.quantile(0.75)),
            median_mid_price=('mid_price', 'median'),
            sample_count=('spread_rate', 'count')
        ).reset_index()
        
        # Ensure all numeric columns are float
        numeric_columns = stats.select_dtypes(include=['float64', 'float32']).columns
        stats[numeric_columns] = stats[numeric_columns].astype(float)
        
        # Replace any infinity values with None/NULL
        stats = stats.replace([float('inf'), float('-inf')], None)
        
        return stats
        
    except Exception as e:
        logger.error(f"Error in calculate_spread_stats: {str(e)}")
        raise

def save_results(conn, stats_df):
    """Save results to database"""
    try:
        with conn.cursor() as cur:
            # Convert the dataframe to a list of tuples
            values = [tuple(x) for x in stats_df.values]
            
            # Insert the data
            execute_values(
                cur,
                """
                INSERT INTO tmp_spread_analysis (
                    date, normalized_symbol, exchange, symbol,
                    median_spread_rate, spread_rate_std, 
                    spread_rate_25th, spread_rate_75th,
                    median_spread_abs, spread_abs_std,
                    spread_abs_25th, spread_abs_75th,
                    median_mid_price, sample_count
                ) VALUES %s
                ON CONFLICT (date, normalized_symbol, exchange) 
                DO UPDATE SET 
                    symbol = EXCLUDED.symbol,
                    median_spread_rate = EXCLUDED.median_spread_rate,
                    spread_rate_std = EXCLUDED.spread_rate_std,
                    spread_rate_25th = EXCLUDED.spread_rate_25th,
                    spread_rate_75th = EXCLUDED.spread_rate_75th,
                    median_spread_abs = EXCLUDED.median_spread_abs,
                    spread_abs_std = EXCLUDED.spread_abs_std,
                    spread_abs_25th = EXCLUDED.spread_abs_25th,
                    spread_abs_75th = EXCLUDED.spread_abs_75th,
                    median_mid_price = EXCLUDED.median_mid_price,
                    sample_count = EXCLUDED.sample_count,
                    created_at = CURRENT_TIMESTAMP
                """,
                values
            )
            conn.commit()
            logger.info(f"Successfully saved {len(stats_df)} records to database")
    except Exception as e:
        logger.error(f"Error in save_results: {str(e)}")
        raise

def analyze_spreads(start_date, end_date):
    """Main function to analyze spreads"""
    conn = None
    try:
        conn = get_db_connection()
        logger.info("Connected to database")
        
        # Create table if not exists
        create_temp_table(conn)
        logger.info("Ensured tmp_spread_analysis table exists")
        
        # Get market data
        df = get_market_data(conn, start_date, end_date)
        logger.info(f"Fetched {len(df)} market data records")
        
        if df.empty:
            logger.warning("No market data found for the specified date range")
            return
        
        # Calculate statistics
        stats = calculate_spread_stats(df)
        logger.info(f"Calculated spread statistics for {len(stats)} symbol-days")
        
        # Save results
        save_results(conn, stats)
        logger.info("Successfully completed spread analysis")
        
    except Exception as e:
        logger.error(f"Error during spread analysis: {str(e)}")
        raise
    finally:
        if conn:
            conn.close()
            logger.info("Database connection closed")

if __name__ == "__main__":
    # Example usage: analyze last 7 days
    end_date = datetime.now()
    start_date = end_date - timedelta(days=7)
    
    analyze_spreads(start_date, end_date)
