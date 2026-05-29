import pandas as pd
from datetime import timedelta
from db import DatabaseConnection

def identify_copycat_tokens(db_connection: DatabaseConnection):
    """
    Identifies copycat tokens based on creation time proximity.
    Returns DataFrame with original and copycat token information.
    """
    query = """
    WITH token_groups AS (
        SELECT 
            token_name,
            mint,
            created_at,
            market_cap_sol as initial_price,
            trader_public_key,
            LAG(created_at) OVER (PARTITION BY token_name ORDER BY created_at) as prev_creation,
            ROW_NUMBER() OVER (PARTITION BY token_name ORDER BY created_at) as creation_order
        FROM token_creation_events
        WHERE token_name IN (
            SELECT token_name 
            FROM token_creation_events 
            GROUP BY token_name 
            HAVING COUNT(*) > 1
        )
    )
    SELECT *,
        CASE 
            WHEN creation_order = 1 THEN 'original'
            WHEN (created_at - prev_creation) <= INTERVAL '15 minutes' THEN 'copycat'
            ELSE 'late_copy'
        END as token_type
    FROM token_groups
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(query)
        return pd.DataFrame(cursor.fetchall(), columns=[
            'token_name', 'mint', 'created_at', 'initial_price', 
            'trader_public_key', 'prev_creation', 'creation_order', 'token_type'
        ])

def analyze_price_metrics(db_connection: DatabaseConnection, copycat_df):
    """
    Analyzes price performance metrics for each token.
    """
    # Get trade events for identified tokens
    mints_list = tuple(copycat_df['mint'].tolist())
    query = """
    WITH price_points AS (
        SELECT 
            mint,
            created_at,
            market_cap_sol as price,
            LAG(market_cap_sol) OVER (PARTITION BY mint ORDER BY created_at) as prev_price,
            FIRST_VALUE(market_cap_sol) OVER (PARTITION BY mint ORDER BY created_at) as initial_price,
            MAX(market_cap_sol) OVER (PARTITION BY mint) as peak_price,
            token_amount,
            v_sol_in_bonding_curve
        FROM pumpfun_trade_events
        WHERE mint IN %s
    )
    SELECT 
        mint,
        initial_price,
        peak_price,
        peak_price / initial_price as peak_multiple,
        SUM(ABS(token_amount)) as total_volume,
        SUM(CASE WHEN price > initial_price * 2 THEN 1 ELSE 0 END) as minutes_above_2x,
        SUM(CASE WHEN price > initial_price * 5 THEN 1 ELSE 0 END) as minutes_above_5x,
        MIN(CASE WHEN price = peak_price THEN created_at END) - 
            MIN(created_at) as time_to_peak
    FROM price_points
    GROUP BY mint, initial_price, peak_price
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(query, (mints_list,))
        return pd.DataFrame(cursor.fetchall(), columns=[
            'mint', 'initial_price', 'peak_price', 'peak_multiple', 
            'total_volume', 'minutes_above_2x', 'minutes_above_5x', 'time_to_peak'
        ])

def analyze_pump_patterns(copycat_df, price_metrics_df):
    """
    Combines copycat information with price performance metrics.
    """
    combined_df = pd.merge(copycat_df, price_metrics_df, on='mint', how='left')
    
    # Analyze performance by token type
    performance_by_type = combined_df.groupby('token_type').agg({
        'peak_multiple': ['mean', 'median', 'max'],
        'time_to_peak': ['mean', 'median'],
        'minutes_above_2x': ['mean', 'median'],
        'minutes_above_5x': ['mean', 'median'],
        'total_volume': ['mean', 'sum']
    }).round(2)
    
    return performance_by_type

def main(db_connection: DatabaseConnection = None):
    # Create database connection if not provided
    if db_connection is None:
        db_connection = DatabaseConnection()
        db_connection.connect()
    
    try:
        # Identify copycat tokens
        print("Identifying copycat tokens...")
        copycat_df = identify_copycat_tokens(db_connection)
        
        # Analyze price metrics
        print("Analyzing price performance...")
        price_metrics_df = analyze_price_metrics(db_connection, copycat_df)
        
        # Combine and analyze patterns
        print("Analyzing pump patterns...")
        performance_metrics = analyze_pump_patterns(copycat_df, price_metrics_df)
        
        return {
            'copycat_tokens': copycat_df,
            'price_metrics': price_metrics_df,
            'performance_summary': performance_metrics
        }
    
    finally:
        # Close connection if we created it
        if db_connection is not None:
            db_connection.close()

def print_analysis_results(results):
    """
    Formats and prints analysis results in a clear, readable way.
    """
    print("\n" + "="*80)
    print("COPYCAT TOKEN ANALYSIS RESULTS")
    print("="*80)

    # 1. Summary Statistics
    print("\n1. OVERALL STATISTICS")
    print("-"*40)
    df = results['copycat_tokens']
    total_tokens = len(df)
    total_unique_names = df['token_name'].nunique()
    print(f"Total tokens analyzed: {total_tokens:,}")
    print(f"Unique token names: {total_unique_names:,}")
    print("\nDistribution by token type:")
    type_dist = df['token_type'].value_counts()
    for token_type, count in type_dist.items():
        print(f"- {token_type}: {count:,} ({count/total_tokens*100:.1f}%)")

    # 2. Top Performing Tokens
    print("\n2. TOP PERFORMING TOKENS BY PEAK MULTIPLE")
    print("-"*40)
    price_metrics = results['price_metrics']
    top_performers = (price_metrics
        .sort_values('peak_multiple', ascending=False)
        .head(40)
        .merge(df[['mint', 'token_name', 'token_type']], on='mint')
    )
    print(top_performers[['token_name', 'token_type', 'peak_multiple', 'time_to_peak', 'total_volume']]
        .to_string(float_format=lambda x: '{:.2f}'.format(x)))

    # 3. Performance Metrics by Token Type
    print("\n3. PERFORMANCE METRICS BY TOKEN TYPE")
    print("-"*40)
    performance = results['performance_summary']
    
    # Flatten multi-level columns
    performance.columns = [f"{col[0]}_{col[1]}" for col in performance.columns]
    
    metrics_to_show = {
        'peak_multiple_mean': 'Avg Peak Multiple',
        'peak_multiple_max': 'Max Peak Multiple',
        'time_to_peak_median': 'Median Time to Peak',
        'minutes_above_2x_mean': 'Avg Minutes Above 2x',
        'minutes_above_5x_mean': 'Avg Minutes Above 5x',
        'total_volume_mean': 'Avg Trading Volume'
    }
    
    formatted_performance = performance[metrics_to_show.keys()].rename(columns=metrics_to_show)
    
    # Convert timedelta to minutes where applicable
    for col in formatted_performance.columns:
        if 'Time' in col:
            formatted_performance[col] = formatted_performance[col].apply(
                lambda x: f"{x.total_seconds()/60:.1f} mins" if pd.notnull(x) else "N/A"
            )
    
    print(formatted_performance.to_string(float_format=lambda x: '{:.2f}'.format(x)))

    # 4. Time-based Analysis
    print("\n4. TIMING ANALYSIS")
    print("-"*40)
    copycat_timing = df[df['token_type'] == 'copycat'].copy()
    copycat_timing['copy_delay'] = (copycat_timing['created_at'] - copycat_timing['prev_creation'])
    delay_stats = copycat_timing['copy_delay'].describe()
    
    print("Copy timing statistics (minutes):")
    for stat, value in delay_stats.items():
        if isinstance(value, timedelta):
            minutes = value.total_seconds() / 60
            print(f"- {stat}: {minutes:.2f}")

def main(db_connection: DatabaseConnection = None):
    # Create database connection if not provided
    if db_connection is None:
        db_connection = DatabaseConnection()
        db_connection.connect()    

    try:
        # Identify copycat tokens
        print("Identifying copycat tokens...")
        copycat_df = identify_copycat_tokens(db_connection)
        
        # Analyze price metrics
        print("Analyzing price performance...")
        price_metrics_df = analyze_price_metrics(db_connection, copycat_df)
        
        # Combine and analyze patterns
        print("Analyzing pump patterns...")
        performance_metrics = analyze_pump_patterns(copycat_df, price_metrics_df)
        
        # Print formatted results
        results = {
            'copycat_tokens': copycat_df,
            'price_metrics': price_metrics_df,
            'performance_summary': performance_metrics
        }
        print_analysis_results(results)
        
        return results
    
    finally:
        if db_connection is not None:
            db_connection.close()

if __name__ == '__main__':
    main()
