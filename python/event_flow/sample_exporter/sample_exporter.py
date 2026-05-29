import os
import sys
import datetime
import psycopg2
import pyarrow as pa
import pyarrow.parquet as pq
from typing import Optional

# Configuration
DB_HOST = os.getenv('DB_HOST')
DB_PORT = os.getenv('DB_PORT', '5432')
DB_NAME = os.getenv('DB_NAME')
DB_USER = os.getenv('DB_USER')
DB_PASSWORD = os.getenv('DB_PASSWORD')

# Define Arrow schema matching the database table
SCHEMA = pa.schema([
    pa.field('id', pa.int32(), False),
    pa.field('mint', pa.string(), False),
    pa.field('symbol', pa.string(), False),
    pa.field('analysis_completion_time', pa.timestamp('us'), False),
    pa.field('pattern_detection_time', pa.timestamp('us'), False),
    pa.field('signal_generation_time', pa.timestamp('us'), False),
    pa.field('early_buy_ratio', pa.float64(), False),
    pa.field('early_sell_ratio', pa.float64(), False),
    pa.field('early_buy_total', pa.float64(), False),
    pa.field('observation_buy_total', pa.float64(), False),
    pa.field('early_sell_total', pa.float64(), False),
    pa.field('observation_sell_total', pa.float64(), False),
    pa.field('num_holders', pa.int32(), False),
    pa.field('early_window_seconds', pa.int32(), False),
    pa.field('observation_window_seconds', pa.int32(), False),
    pa.field('price', pa.float64(), False),
    pa.field('passed_filter', pa.bool_(), False),
    pa.field('max_return_5m', pa.float64(), True),
    pa.field('max_return_15m', pa.float64(), True),
    pa.field('max_return_30m', pa.float64(), True),
    pa.field('time_to_20pct_seconds', pa.int32(), True),
    pa.field('time_to_50pct_seconds', pa.int32(), True),
    pa.field('time_to_100pct_seconds', pa.int32(), True),
    pa.field('time_to_2x_seconds', pa.int32(), True),
    pa.field('time_to_5x_seconds', pa.int32(), True),
    pa.field('time_to_10x_seconds', pa.int32(), True),
    pa.field('metrics_updated_at', pa.timestamp('us'), True)
])

def get_target_date() -> datetime.date:
    """Get target date from CLI or environment variable"""
    if len(sys.argv) > 1:
        return datetime.datetime.strptime(sys.argv[1], '%Y-%m-%d').date()
    date_str = os.getenv('TARGET_DATE')
    if not date_str:
        raise ValueError("No target date provided. Use TARGET_DATE env var or pass as CLI arg")
    return datetime.datetime.strptime(date_str, '%Y-%m-%d').date()

def fetch_data_from_db(target_date: datetime.date) -> list:
    """Fetch token selection data for a specific day"""
    query = """
        SELECT * FROM token_selections
        WHERE DATE(signal_generation_time) = %s
    """
    with psycopg2.connect(
        host=DB_HOST,
        port=DB_PORT,
        dbname=DB_NAME,
        user=DB_USER,
        password=DB_PASSWORD,
        options='-c timezone=UTC',
    ) as conn:
        with conn.cursor() as cur:
            cur.execute(query, (target_date,))
            return cur.fetchall()

def write_parquet_file(data: list, output_dir: str, target_date: datetime.date):
    """Write data to Parquet file in local directory"""
    # Convert to Arrow Table
    table = pa.Table.from_pylist(
        [dict(zip(SCHEMA.names, row)) for row in data],
        schema=SCHEMA
    )
    
    # Create output directory if it doesn't exist
    os.makedirs(output_dir, exist_ok=True)
    
    # Write to Parquet file
    output_path = os.path.join(
        output_dir,
        f"token_selections_{target_date.strftime('%Y-%m-%d')}.parquet"
    )
    pq.write_table(table, output_path)

def main():
    try:
        # Get target date
        target_date = get_target_date()
        
        # Get output directory from CLI or environment
        if len(sys.argv) > 2:
            output_dir = sys.argv[2]
        else:
            output_dir = os.getenv('OUTPUT_DIR', './output')
        
        # Fetch data from database
        print(f"Fetching data for {target_date}...")
        data = fetch_data_from_db(target_date)
        if not data:
            print(f"No data found for {target_date}")
            return
        
        # Write to Parquet file
        print(f"Writing Parquet file to {output_dir}...")
        write_parquet_file(data, output_dir, target_date)
        
        print(f"Successfully exported data for {target_date} to {output_dir}")
    except Exception as e:
        print(f"Error: {str(e)}")
        sys.exit(1)

if __name__ == "__main__":
    main()
