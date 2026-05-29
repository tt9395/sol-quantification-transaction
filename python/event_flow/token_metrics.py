import pandas as pd
import numpy as np
from datetime import timedelta
from db import DatabaseConnection

def load_token_creations(db_connection: DatabaseConnection):
    """Load token creation events and classify tokens."""
    query = """
    SELECT 
        token_name,
        mint,
        created_at,
        market_cap_sol as initial_price,
        trader_public_key
    FROM token_creation_events
    ORDER BY token_name, created_at
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(query)
        df = pd.DataFrame(cursor.fetchall(), columns=[
            'token_name', 'mint', 'created_at', 'initial_price', 'trader_public_key'
        ])
        duplicate_mints = df[df['mint'].duplicated()]['mint'].unique()
        if len(duplicate_mints) > 0:
            print(f"Found {len(duplicate_mints)} duplicate mints in token creations")
    
    # Classify tokens and calculate copy delay
    df['prev_creation'] = df.groupby('token_name')['created_at'].shift()
    df['copy_delay'] = (df['created_at'] - df['prev_creation']).dt.total_seconds()
    df['creation_order'] = df.groupby('token_name').cumcount() + 1
    
    df['token_type'] = 'original'  # default
    df.loc[df['creation_order'] > 1, 'token_type'] = 'late_copy'  # all non-first are late by default
    df.loc[(df['creation_order'] > 1) & (df['copy_delay'] <= 900), 'token_type'] = 'copycat'  # 15 minutes = 900 seconds
    
    return df

def load_trade_events(db_connection: DatabaseConnection):
    """Load trade events."""
    query = """
    SELECT 
        mint,
        created_at,
        market_cap_sol as price,
        trader_public_key,
        token_amount,
        tx_type
    FROM pumpfun_trade_events
    ORDER BY mint, created_at
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(query)
        return pd.DataFrame(cursor.fetchall(), columns=[
            'mint', 'created_at', 'price', 'trader_public_key', 'token_amount', 'tx_type'
        ])

def calculate_token_metrics(tokens_df: pd.DataFrame, trades_df: pd.DataFrame) -> pd.DataFrame:
    """Calculate metrics for each token."""

    # Drop duplicates keeping the first occurrence for tokens
    tokens_df = tokens_df.drop_duplicates(subset=['mint'], keep='first')
    
    # Initialize metrics DataFrame with token creation info
    metrics = tokens_df[['mint', 'token_name', 'token_type', 'created_at', 'initial_price', 'copy_delay']].copy()
    metrics = metrics.rename(columns={'created_at': 'creation_time'})
    
    # Calculate trade-based metrics for tokens that have trades
    trade_metrics = []
    
    for mint, group in trades_df.groupby('mint'):
        # Sort trades by time
        group = group.sort_values('created_at')
        
        # Get token creation time
        token_info = tokens_df[tokens_df['mint'] == mint].iloc[0]
        initial_price = token_info['initial_price']
        creation_time = token_info['created_at']
        
        # Price metrics
        peak_price = group['price'].max()
        lowest_price = group['price'].min()
        peak_multiple = peak_price / initial_price
        
        # Time to peak
        peak_time = group[group['price'] == peak_price]['created_at'].iloc[0]
        seconds_to_peak = (peak_time - creation_time).total_seconds()
        
        # Calculate time above thresholds
        def calculate_time_above_multiple(price_multiple):
            above_threshold = group['price'] >= (initial_price * price_multiple)
            if not above_threshold.any():
                return 0
            
            # Calculate time spans when price is above threshold
            time_spans = group[above_threshold]['created_at'].diff()
            return time_spans.dt.total_seconds().sum()
        
        seconds_above_2x = calculate_time_above_multiple(2)
        seconds_above_5x = calculate_time_above_multiple(5)
        seconds_above_10x = calculate_time_above_multiple(10)
        
        # Trading metrics
        total_trades = len(group)
        unique_traders = group['trader_public_key'].nunique()
        total_volume = group['token_amount'].abs().sum()
        
        # Success flags
        ever_reached_2x = (group['price'] >= (initial_price * 2)).any()
        ever_reached_5x = (group['price'] >= (initial_price * 5)).any()
        ever_reached_10x = (group['price'] >= (initial_price * 10)).any()
        
        trade_metrics.append({
            'mint': mint,
            'peak_price': peak_price,
            'lowest_price': lowest_price,
            'peak_multiple': peak_multiple,
            'seconds_to_peak': seconds_to_peak,
            'seconds_above_2x': seconds_above_2x,
            'seconds_above_5x': seconds_above_5x,
            'seconds_above_10x': seconds_above_10x,
            'total_trades': total_trades,
            'unique_traders': unique_traders,
            'total_volume': total_volume,
            'ever_reached_2x': ever_reached_2x,
            'ever_reached_5x': ever_reached_5x,
            'ever_reached_10x': ever_reached_10x
        })
    
    # Convert trade metrics to DataFrame and merge with base metrics
    if trade_metrics:
        trade_metrics_df = pd.DataFrame(trade_metrics)
        metrics = metrics.merge(trade_metrics_df, on='mint', how='left')
    
    # Fill NaN values for tokens without trades
    metrics = metrics.fillna({
        'peak_price': metrics['initial_price'],
        'lowest_price': metrics['initial_price'],
        'peak_multiple': 1.0,
        'seconds_to_peak': 0,
        'seconds_above_2x': 0,
        'seconds_above_5x': 0,
        'seconds_above_10x': 0,
        'total_trades': 0,
        'unique_traders': 0,
        'total_volume': 0,
        'ever_reached_2x': False,
        'ever_reached_5x': False,
        'ever_reached_10x': False
    })
    
    return metrics
def save_metrics(metrics_df: pd.DataFrame, db_connection: DatabaseConnection, batch_size: int = 500):
    """Save metrics to database using optimized batch insert with configurable batch size."""
    create_table_query = """
    CREATE TABLE IF NOT EXISTS token_metrics (
        mint VARCHAR(44) PRIMARY KEY,
        token_name VARCHAR(100) NOT NULL,
        token_type VARCHAR(20) NOT NULL,
        creation_time TIMESTAMP WITH TIME ZONE NOT NULL,
        copy_delay_seconds NUMERIC,
        initial_price DECIMAL(20, 9) NOT NULL,
        peak_price DECIMAL(20, 9) NOT NULL,
        lowest_price DECIMAL(20, 9) NOT NULL,
        peak_multiple DECIMAL(10, 4) NOT NULL,
        seconds_to_peak INTEGER,
        seconds_above_2x INTEGER NOT NULL,
        seconds_above_5x INTEGER NOT NULL,
        seconds_above_10x INTEGER NOT NULL,
        total_trades INTEGER NOT NULL,
        unique_traders INTEGER NOT NULL,
        total_volume DECIMAL(20, 6) NOT NULL,
        ever_reached_2x BOOLEAN NOT NULL,
        ever_reached_5x BOOLEAN NOT NULL,
        ever_reached_10x BOOLEAN NOT NULL,
        updated_at TIMESTAMP WITH TIME ZONE DEFAULT CURRENT_TIMESTAMP
    )
    """
    
    # Convert DataFrame to list of tuples for faster processing
    columns = ['mint', 'token_name', 'token_type', 'creation_time', 'copy_delay',
               'initial_price', 'peak_price', 'lowest_price', 'peak_multiple',
               'seconds_to_peak', 'seconds_above_2x', 'seconds_above_5x', 'seconds_above_10x',
               'total_trades', 'unique_traders', 'total_volume',
               'ever_reached_2x', 'ever_reached_5x', 'ever_reached_10x']
    
    values = [tuple(x) for x in metrics_df[columns].values]
    
    # Construct faster batch INSERT
    insert_query = """
    INSERT INTO token_metrics (
        mint, token_name, token_type, creation_time, copy_delay_seconds,
        initial_price, peak_price, lowest_price, peak_multiple,
        seconds_to_peak, seconds_above_2x, seconds_above_5x, seconds_above_10x,
        total_trades, unique_traders, total_volume,
        ever_reached_2x, ever_reached_5x, ever_reached_10x
    ) VALUES %s
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(create_table_query)
        cursor.execute("TRUNCATE TABLE token_metrics")
        
        # Use psycopg2.extras.execute_values for much faster batch insert
        from psycopg2.extras import execute_values
        execute_values(cursor, insert_query, values, page_size=batch_size)
        
        print(f"Inserted {len(values)} rows in optimized batch operation")

def main(db_connection: DatabaseConnection = None):
    if db_connection is None:
        db_connection = DatabaseConnection()
        db_connection.connect()
    
    try:
        # Load data
        print("Loading token creation events...")
        tokens_df = load_token_creations(db_connection)
        
        print("Loading trade events...")
        trades_df = load_trade_events(db_connection)
        
        # Calculate metrics
        print("Calculating token metrics...")
        metrics_df = calculate_token_metrics(tokens_df, trades_df)
        
        # Save results
        print("Saving metrics to database...")
        save_metrics(metrics_df, db_connection)
        
        return metrics_df
        
    finally:
        if db_connection is not None:
            db_connection.close()

if __name__ == '__main__':
    main()
