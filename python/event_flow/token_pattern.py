import matplotlib
matplotlib.use('Agg')  # Use non-interactive backend

import pandas as pd
import numpy as np
from datetime import timedelta
import matplotlib.pyplot as plt
import seaborn as sns
from db import DatabaseConnection
import psycopg2

def fetch_token_creation_data(db_connection: DatabaseConnection):
    """
    Fetch token creation events from database.
    Only fetches tokens that have multiple instances of the same name.
    """
    query = """
    WITH multiple_tokens AS (
        SELECT token_name
        FROM token_creation_events
        GROUP BY token_name
        HAVING COUNT(*) > 1
    )
    SELECT 
        token_name,
        created_at,
        mint,
        trader_public_key,
        market_cap_sol
    FROM token_creation_events
    WHERE token_name IN (SELECT token_name FROM multiple_tokens)
    ORDER BY token_name, created_at;
    """
    
    with db_connection.get_cursor() as cursor:
        cursor.execute(query)
        return pd.DataFrame(cursor.fetchall(), columns=[
            'token_name', 'created_at', 'mint', 
            'trader_public_key', 'market_cap_sol'
        ])

def analyze_time_windows(df):
    """
    Analyze copycat patterns across different time windows.
    Returns statistics about clustering patterns.
    """
    windows = [1, 2, 3, 5, 15, 30, 60]
    window_stats = []
    
    for window in windows:
        window_delta = timedelta(minutes=window)
        clusters = []
        
        # Group by token name
        for name, group in df.groupby('token_name'):
            if len(group) < 2:
                continue
                
            # Sort by creation time
            group = group.sort_values('created_at')
            
            # Find clusters within the time window
            current_cluster = []
            for idx, row in group.iterrows():
                if not current_cluster:
                    current_cluster = [row]
                elif (row['created_at'] - current_cluster[0]['created_at']) <= window_delta:
                    current_cluster.append(row)
                else:
                    if len(current_cluster) > 1:
                        clusters.extend(current_cluster[1:])  # Add all but first token as copies
                    current_cluster = [row]
            
            # Handle last cluster
            if len(current_cluster) > 1:
                clusters.extend(current_cluster[1:])
        
        stats = {
            'window_minutes': window,
            'tokens_within_window': len(clusters),
            'pct_of_copycats': len(clusters) / len(df) * 100,
            'unique_names_in_window': len(set(token['token_name'] for token in clusters))
        }
        window_stats.append(stats)
    
    return pd.DataFrame(window_stats)

def analyze_cluster_patterns(df):
    """
    Analyze patterns within copycat clusters.
    """
    results = []
    
    for name, group in df.groupby('token_name'):
        if len(group) < 2:
            continue
            
        # Sort by time
        group = group.sort_values('created_at')
        
        # Calculate time differences
        time_diffs = group['created_at'].diff()
        
        result = {
            'token_name': name,
            'total_copies': len(group),
            'time_span_hours': (group['created_at'].max() - group['created_at'].min()).total_seconds() / 3600,
            'min_gap_minutes': time_diffs.dt.total_seconds().min() / 60 if len(time_diffs.dropna()) > 0 else None,
            'median_gap_minutes': time_diffs.dt.total_seconds().median() / 60 if len(time_diffs.dropna()) > 0 else None,
            'unique_creators': group['trader_public_key'].nunique(),
            'avg_market_cap': group['market_cap_sol'].mean()
        }
        
        results.append(result)
    
    return pd.DataFrame(results)

def plot_time_distributions(df):
    """
    Create visualizations of copycat timing patterns.
    """
    # Ensure time_diff column is created
    df = df.sort_values(['token_name', 'created_at'])
    df['time_diff'] = df.groupby('token_name')['created_at'].diff()
    
    # Convert time differences to minutes
    time_diffs_minutes = df['time_diff'].dt.total_seconds() / 60
    
    # Create figure with multiple subplots
    fig, (ax1, ax2) = plt.subplots(2, 1, figsize=(12, 10))
    
    # Plot 1: Distribution of time gaps (up to 60 minutes)
    sns.histplot(data=time_diffs_minutes[time_diffs_minutes <= 60], 
                bins=30, ax=ax1)
    ax1.set_title('Distribution of Time Gaps Between Copycat Tokens (≤ 60 minutes)')
    ax1.set_xlabel('Minutes Between Tokens')
    ax1.set_ylabel('Count')
    
    # Plot 2: Box plot of time gaps by token name (top 10 most copied)
    top_tokens = df.groupby('token_name').size().nlargest(10).index
    token_gaps = df[df['token_name'].isin(top_tokens)].copy()
    token_gaps['time_diff_minutes'] = token_gaps['time_diff'].dt.total_seconds() / 60
    
    sns.boxplot(data=token_gaps, x='token_name', y='time_diff_minutes',
               ax=ax2)
    ax2.set_title('Time Gaps Distribution for Top 10 Most Copied Tokens')
    ax2.set_xlabel('Token Name')
    ax2.set_ylabel('Minutes Between Tokens')
    plt.xticks(rotation=45)
    
    plt.tight_layout()
    return fig

def main(db_connection: DatabaseConnection = None):
    """
    Main analysis function.
    """
    # Create database connection if not provided
    if db_connection is None:
        db_connection = DatabaseConnection()
        db_connection.connect()
    
    try:
        # Fetch data
        print("Fetching token creation data...")
        df = fetch_token_creation_data(db_connection)
        
        # Analyze time windows
        print("\nAnalyzing time windows...")
        window_stats = analyze_time_windows(df)
        print("\nTime Window Statistics:")
        print(window_stats)
        
        # Analyze cluster patterns
        print("\nAnalyzing cluster patterns...")
        cluster_patterns = analyze_cluster_patterns(df)
        print("\nTop 10 Most Copied Tokens:")
        print(cluster_patterns.nlargest(10, 'total_copies'))
        
        # Create visualizations
        print("\nGenerating visualizations...")
        fig = plot_time_distributions(df)
        
        # Save the plot to a file
        plt.savefig('copycat_token_distributions.png')
        plt.close(fig)  # Close the figure to free up memory
        
        return {
            'data': df,
            'window_stats': window_stats,
            'cluster_patterns': cluster_patterns,
            'plots': 'copycat_token_distributions.png'
        }
    
    finally:
        # Close connection if we created it
        if db_connection is not None:
            db_connection.close()

if __name__ == '__main__':
    main()
