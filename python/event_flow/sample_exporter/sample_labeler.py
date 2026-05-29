import duckdb
import os
from typing import List
import argparse
from datetime import datetime, timedelta


def label_dataset(
    token_selections_path: str, token_trade_events_dirs: List[str], output_path: str
):
    # Initialize DuckDB connection
    con = duckdb.connect(database=":memory:")

    # 1. Read and load token_selections
    con.sql(
        f"""
        CREATE TABLE token_selections AS
        SELECT * FROM read_parquet('{token_selections_path}');
    """
    )

    print(f"Loaded {con.sql('SELECT COUNT(*) FROM token_selections').fetchone()[0]} rows into token_selections")

    dirs = ",".join(f"'{dir}/*.parquet'" for dir in token_trade_events_dirs)
    print(f"token_trade_events parquet dirs: {dirs}")

    # 2. Read and load token_trade_events
    con.sql(
        f"""
        CREATE TABLE token_trade_events AS
        SELECT * FROM read_parquet([{dirs}]);
    """
    )

    # 3. Run query to update token_selections
    # Run the update query
    con.sql(
        """
        UPDATE token_selections
        SET 
            max_return_5m = GREATEST((mr.max_return_5m - 1) * 100, 0.0),
            max_return_15m = GREATEST((mr.max_return_15m - 1) * 100, 0.0),
            max_return_30m = GREATEST((mr.max_return_30m - 1) * 100, 0.0),
            time_to_20pct_seconds = FLOOR(tr.time_to_20pct_seconds),
            time_to_50pct_seconds = FLOOR(tr.time_to_50pct_seconds),
            time_to_100pct_seconds = FLOOR(tr.time_to_100pct_seconds),
            time_to_2x_seconds = FLOOR(tr.time_to_2x_seconds),
            time_to_5x_seconds = FLOOR(tr.time_to_5x_seconds),
            time_to_10x_seconds = FLOOR(tr.time_to_10x_seconds)
        FROM (
            -- Calculate max returns
            SELECT 
                mint,
                signal_generation_time,
                MAX(CASE WHEN created_at <= signal_generation_time + INTERVAL 5 MINUTE 
                    THEN trade_price / base_price 
                    ELSE NULL END) as max_return_5m,
                MAX(CASE WHEN created_at <= signal_generation_time + INTERVAL 15 MINUTE 
                    THEN trade_price / base_price 
                    ELSE NULL END) as max_return_15m,
                MAX(trade_price / base_price) as max_return_30m
            FROM (
                SELECT 
                    a.mint,
                    a.price as base_price,
                    a.signal_generation_time,
                    b.vSolInBondingCurve / b.vTokensInBondingCurve as trade_price,
                    b.created_at
                FROM token_selections a
                LEFT JOIN token_trade_events b
                    ON a.mint = b.mint
                    AND b.txType = 'buy'
                    AND b.created_at > a.signal_generation_time
                    AND b.created_at <= a.signal_generation_time + INTERVAL 30 MINUTE
            ) joined_data
            GROUP BY mint, signal_generation_time
        ) mr
        LEFT JOIN (
            -- Calculate time to threshold returns
            SELECT 
                mint,
                signal_generation_time,
                MIN(CASE WHEN trade_price / base_price >= 1.20 
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_20pct_seconds,
                MIN(CASE WHEN trade_price / base_price >= 1.50 
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_50pct_seconds,
                MIN(CASE WHEN trade_price / base_price >= 2.0
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_100pct_seconds,
                MIN(CASE WHEN trade_price / base_price >= 3.0
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_2x_seconds,
                MIN(CASE WHEN trade_price / base_price >= 6.0
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_5x_seconds,
                MIN(CASE WHEN trade_price / base_price >= 11.0
                    THEN EXTRACT(EPOCH FROM (created_at - signal_generation_time))
                    ELSE NULL END) as time_to_10x_seconds
            FROM (
                SELECT 
                    a.mint,
                    a.price as base_price,
                    a.signal_generation_time,
                    b.vSolInBondingCurve / b.vTokensInBondingCurve as trade_price,
                    b.created_at
                FROM token_selections a
                LEFT JOIN token_trade_events b
                    ON a.mint = b.mint
                    AND b.txType = 'buy'
                    AND b.created_at > a.signal_generation_time
                    AND b.created_at <= a.signal_generation_time + INTERVAL 30 MINUTE
            ) joined_data
            GROUP BY mint, signal_generation_time
        ) tr
            ON mr.mint = tr.mint 
            AND mr.signal_generation_time = tr.signal_generation_time 
        WHERE token_selections.mint = mr.mint 
        AND token_selections.signal_generation_time = mr.signal_generation_time;
    """
    )

    # 4. Write the result to parquet
    con.sql(
        f"""
        COPY token_selections TO '{output_path}' (FORMAT PARQUET)
    """
    )

    # Close the connection
    con.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(
        description="Label token selection dataset with trade events"
    )
    parser.add_argument(
        "--date", required=True, help="Date to process in YYYY-MM-DD format"
    )
    parser.add_argument(
        "--input_dir", required=True, help="Input directory for token selections"
    )
    parser.add_argument(
        "--output_dir",
        required=True,
        help="Output directory for labeled token selections",
    )
    args = parser.parse_args()

    date = args.date
    # Validate date format
    try:
        datetime.strptime(date, "%Y-%m-%d")
    except ValueError:
        raise ValueError("Date must be in YYYY-MM-DD format")

    input_dir = args.input_dir
    output_dir = args.output_dir
    token_selections_data_path = f"{input_dir}/token_selections_{date}.parquet"
    
    # Get following date for trade events
    next_date = (datetime.strptime(date, "%Y-%m-%d") + timedelta(days=1)).strftime(
        "%Y-%m-%d"
    )
    token_trade_events_data_dirs = [
        f"{input_dir}/token_trade_events/{date}"
    ]
    next_date_dir = f"{input_dir}/token_trade_events/{next_date}"
    if os.path.exists(next_date_dir):
        token_trade_events_data_dirs.append(next_date_dir)

    # Create output directory if it doesn't exist
    os.makedirs(output_dir, exist_ok=True)
    print(f"Output directory: {output_dir}")

    output_parquet_path = f"{output_dir}/token_selections_{date}.fixed.parquet"

    label_dataset(
        token_selections_data_path, token_trade_events_data_dirs, output_parquet_path
    )
