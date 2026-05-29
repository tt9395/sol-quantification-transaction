import os
import psycopg2
from datetime import datetime, timedelta
import pytz
from typing import List, Tuple, Optional
import logging

# Configure logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)

def get_db_connection(
    dbname: str = "your_db_name",
    user: str = "your_user",
    password: str = "your_password",
    host: str = "localhost"
) -> psycopg2.extensions.connection:
    """Create a database connection."""
    db_params = {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }
    return psycopg2.connect(**db_params)
    

def get_records_with_missing_next_funding(conn) -> List[Tuple]:
    """Fetch records that need next_funding_time updates."""
    query = """
    SELECT id, symbol, exchange, timestamp
    FROM funding_rates
    WHERE next_funding_time IS NULL
    ORDER BY timestamp;
    """
    with conn.cursor() as cur:
        cur.execute(query)
        return cur.fetchall()

def estimate_next_funding_time(timestamp: datetime) -> datetime:
    """
    Estimate the next funding time assuming 8-hour intervals.
    Funding times are typically at 00:00, 08:00, and 16:00 UTC.
    """
    utc_time = timestamp.astimezone(pytz.UTC)
    
    # Find the next funding hour (0, 8, or 16)
    funding_hours = [0, 8, 16]
    current_hour = utc_time.hour
    
    next_hour = None
    for hour in funding_hours:
        if hour > current_hour:
            next_hour = hour
            break
    
    if next_hour is None:  # If current hour is past 16:00
        next_hour = 0
        utc_time += timedelta(days=1)
    
    # Set the next funding time
    next_funding = utc_time.replace(
        hour=next_hour,
        minute=0,
        second=0,
        microsecond=0
    )
    
    # If the timestamp is exactly at a funding time, add 8 hours
    if utc_time.hour in funding_hours and utc_time.minute == 0:
        next_funding += timedelta(hours=8)
        
    return next_funding

def update_next_funding_times(conn, batch_size: int = 1000) -> None:
    """Update next_funding_time for records in batches."""
    records = get_records_with_missing_next_funding(conn)
    total_records = len(records)
    logger.info(f"Found {total_records} records to update")
    
    updated_count = 0
    
    try:
        with conn.cursor() as cur:
            for i in range(0, total_records, batch_size):
                batch = records[i:i + batch_size]
                update_data = [
                    (estimate_next_funding_time(record[3]), record[0])
                    for record in batch
                ]
                
                # Batch update
                cur.executemany(
                    """
                    UPDATE funding_rates 
                    SET next_funding_time = %s
                    WHERE id = %s
                    """,
                    update_data
                )
                
                updated_count += len(batch)
                logger.info(f"Updated {updated_count}/{total_records} records")
                
                # Commit each batch
                conn.commit()
                
    except Exception as e:
        conn.rollback()
        logger.error(f"Error updating records: {e}")
        raise
    
    logger.info("Completed updating next funding times")

def verify_updates(conn) -> None:
    """Verify that all records have been updated correctly."""
    with conn.cursor() as cur:
        # Check for any remaining NULL values
        cur.execute("SELECT COUNT(*) FROM funding_rates WHERE next_funding_time IS NULL")
        null_count = cur.fetchone()[0]
        
        # Check for invalid times (e.g., next funding time before timestamp)
        cur.execute("""
            SELECT COUNT(*)
            FROM funding_rates
            WHERE next_funding_time < timestamp
        """)
        invalid_count = cur.fetchone()[0]
        
        if null_count > 0:
            logger.warning(f"Found {null_count} records still missing next_funding_time")
        if invalid_count > 0:
            logger.warning(f"Found {invalid_count} records with invalid next_funding_time")
        
        if null_count == 0 and invalid_count == 0:
            logger.info("Verification passed: All records updated correctly")

def main():
    """Main function to run the update process."""
    conn = None
    try:
        conn = get_db_connection()
        logger.info("Connected to database")
        
        # Update the records
        update_next_funding_times(conn)
        
        # Verify the updates
        verify_updates(conn)
        
    except Exception as e:
        logger.error(f"Error in main process: {e}")
        raise
    finally:
        if conn is not None:
            conn.close()
            logger.info("Database connection closed")

if __name__ == "__main__":
    main()
