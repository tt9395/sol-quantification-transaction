import os
import sys
import datetime
import psycopg2
import pyarrow as pa
import pyarrow.parquet as pq
from typing import Optional

# Configuration
DB_HOST = os.getenv("DB_HOST")
DB_PORT = os.getenv("DB_PORT", "5432")
DB_NAME = os.getenv("DB_NAME")
DB_USER = os.getenv("DB_USER")
DB_PASSWORD = os.getenv("DB_PASSWORD")

# Define Arrow schemas matching the database tables
CONFIG = {
    "token_selections": {
        "time_column": "signal_generation_time",
        "schema": pa.schema(
            [
                pa.field("id", pa.int32(), False),
                pa.field("mint", pa.string(), False),
                pa.field("symbol", pa.string(), False),
                pa.field("analysis_completion_time", pa.timestamp("us"), False),
                pa.field("pattern_detection_time", pa.timestamp("us"), False),
                pa.field("signal_generation_time", pa.timestamp("us"), False),
                pa.field("early_buy_ratio", pa.float64(), False),
                pa.field("early_sell_ratio", pa.float64(), False),
                pa.field("early_buy_total", pa.float64(), False),
                pa.field("observation_buy_total", pa.float64(), False),
                pa.field("early_sell_total", pa.float64(), False),
                pa.field("observation_sell_total", pa.float64(), False),
                pa.field("num_holders", pa.int32(), False),
                pa.field("early_window_seconds", pa.int32(), False),
                pa.field("observation_window_seconds", pa.int32(), False),
                pa.field("price", pa.float64(), False),
                pa.field("passed_filter", pa.bool_(), False),
                pa.field("max_return_5m", pa.float64(), True),
                pa.field("max_return_15m", pa.float64(), True),
                pa.field("max_return_30m", pa.float64(), True),
                pa.field("time_to_20pct_seconds", pa.int32(), True),
                pa.field("time_to_50pct_seconds", pa.int32(), True),
                pa.field("time_to_100pct_seconds", pa.int32(), True),
                pa.field("time_to_2x_seconds", pa.int32(), True),
                pa.field("time_to_5x_seconds", pa.int32(), True),
                pa.field("time_to_10x_seconds", pa.int32(), True),
                pa.field("metrics_updated_at", pa.timestamp("us"), True),
            ]
        ),
    },
    "token_creation_events": {
        "time_column": "created_at",
        "schema": pa.schema(
            [
                pa.field("id", pa.int32(), False),
                pa.field("signature", pa.string(), False),
                pa.field("mint", pa.string(), False),
                pa.field("trader_public_key", pa.string(), False),
                pa.field("tx_type", pa.string(), False),
                pa.field("initial_buy", pa.decimal128(20, 6), False),
                pa.field("bonding_curve_key", pa.string(), False),
                pa.field("v_tokens_in_bonding_curve", pa.decimal128(20, 6), False),
                pa.field("v_sol_in_bonding_curve", pa.decimal128(20, 6), False),
                pa.field("market_cap_sol", pa.decimal128(20, 9), False),
                pa.field("token_name", pa.string(), False),
                pa.field("token_symbol", pa.string(), False),
                pa.field("text", pa.string(), False),
                pa.field("created_at", pa.timestamp("us"), False),
            ]
        ),
    },
    "pumpfun_trade_events": {
        "time_column": "created_at",
        "schema": pa.schema(
            [
                pa.field("id", pa.int32(), False),
                pa.field("signature", pa.string(), False),
                pa.field("mint", pa.string(), False),
                pa.field("trader_public_key", pa.string(), False),
                pa.field("tx_type", pa.string(), False),
                pa.field("token_amount", pa.decimal128(30, 6), False),
                pa.field("new_token_balance", pa.decimal128(30, 6), True),
                pa.field("bonding_curve_key", pa.string(), True),
                pa.field("v_tokens_in_bonding_curve", pa.decimal128(30, 6), False),
                pa.field("v_sol_in_bonding_curve", pa.decimal128(30, 9), False),
                pa.field("market_cap_sol", pa.decimal128(30, 9), False),
                pa.field("created_at", pa.timestamp("us"), False),
            ]
        ),
        "batch_size": 200000,
    },
}


def get_target_date() -> datetime.date:
    """Get target date from CLI or environment variable"""
    if len(sys.argv) > 1:
        return datetime.datetime.strptime(sys.argv[1], "%Y-%m-%d").date()
    date_str = os.getenv("TARGET_DATE")
    if not date_str:
        raise ValueError(
            "No target date provided. Use TARGET_DATE env var or pass as CLI arg"
        )
    return datetime.datetime.strptime(date_str, "%Y-%m-%d").date()


def fetch_data_from_db(
    table: str, time_column: str, target_date: datetime.date
) -> list:
    """Fetch data for a specific database table and day"""
    query = f"""
        SELECT * FROM {table}
        WHERE DATE({time_column}) = %s
    """
    with psycopg2.connect(
        host=DB_HOST,
        port=DB_PORT,
        dbname=DB_NAME,
        user=DB_USER,
        password=DB_PASSWORD,
        options="-c timezone=UTC",
    ) as conn:
        with conn.cursor() as cur:
            cur.execute(query, (target_date,))
            return cur.fetchall()


def write_parquet_file(
    dataset_name: str,
    data: list,
    schema: pa.schema,
    output_dir: str,
    target_date: datetime.date,
):
    """Write data to Parquet file in local directory"""
    # Convert to Arrow Table
    table = pa.Table.from_pylist(
        [dict(zip(schema.names, row)) for row in data], schema=schema
    )

    # Create output directory if it doesn't exist
    os.makedirs(output_dir, exist_ok=True)

    # Write to Parquet file
    output_path = os.path.join(
        output_dir, f"{dataset_name}_{target_date.strftime('%Y-%m-%d')}.parquet"
    )
    pq.write_table(table, output_path)

def fetch_and_write_parquet_in_batch(
    table: str, time_column: str, target_date: datetime.date, schema: pa.schema, output_dir: str, batch_size=200000
):
    """
    Reads data from PostgreSQL and writes to Parquet files in small batches.
    """
    # Ensure the output directory exists
    os.makedirs(output_dir, exist_ok=True)

    # Connect to PostgreSQL
    """Fetch data for a specific database table and day"""
    query = f"""
        SELECT * FROM {table}
        WHERE DATE({time_column}) = %s
    """
    with psycopg2.connect(
        host=DB_HOST,
        port=DB_PORT,
        dbname=DB_NAME,
        user=DB_USER,
        password=DB_PASSWORD,
        options="-c timezone=UTC",
    ) as conn:
        with conn.cursor(name="parquet_cursor") as cur:
            cur.execute(query, (target_date,))

            # Read data in batches and write to Parquet files
            file_count = 0
            while True:
                rows = cur.fetchmany(batch_size)
                if not rows:
                    break

                print(f"Processing batch {file_count} of {len(rows)} rows...")

                # Convert to Arrow Table
                pa_table = pa.Table.from_pylist(
                    [dict(zip(schema.names, row)) for row in rows], schema=schema
                )

                # Write the Arrow Table to a Parquet file
                output_path = os.path.join(
                    output_dir, f"{table}_{target_date.strftime('%Y-%m-%d')}_{file_count}.parquet"
                )

                pq.write_table(pa_table, output_path)
                print(f"Written {len(rows)} rows to {output_path}")

                file_count += 1

            print(f"Finished writing {file_count} Parquet files.")


# e.g., export TARGET_DATE=2025-01-03 DATASET_NAME=pumpfun_trade_events && python python/event_flow/sample_exporter/dataset_exporter.py
def main():
    try:
        # Get target date
        target_date = get_target_date()

        # Get dataset name
        dataset_name = os.getenv("DATASET_NAME", "token_selections")

        # Get output directory from CLI or environment
        if len(sys.argv) > 2:
            output_dir = sys.argv[2]
        else:
            output_dir = os.getenv("OUTPUT_DIR", "./output")

        if dataset_name not in CONFIG:
            print(f"Invalid dataset name: {dataset_name}")
            return

        # Get time column and schema for the dataset
        config = CONFIG[dataset_name]
        time_column = config["time_column"]
        schema = config["schema"]
        batch_size = config.get("batch_size", None)

        if batch_size:
            # Fetch data from database and write to parquet in batches
            print(f"Fetching data for {dataset_name} on date {target_date}...")
            fetch_and_write_parquet_in_batch(dataset_name, time_column, target_date, schema, output_dir, batch_size)
        else:
            # Fetch data from database
            print(f"Fetching data for {dataset_name} on date {target_date}...")
            data = fetch_data_from_db(dataset_name, time_column, target_date)
            if not data:
                print(f"No data found for {target_date}")
                return

            # Write to Parquet file
            print(f"Writing Parquet file to {output_dir}...")
            write_parquet_file(dataset_name, data, schema, output_dir, target_date)

        print(f"Successfully exported data for {target_date} to {output_dir}")
    except Exception as e:
        print(f"Error: {str(e)}")
        raise e
        sys.exit(1)


if __name__ == "__main__":
    main()
