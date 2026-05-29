import psycopg2
from psycopg2.extras import execute_batch
from typing import List, Tuple
import logging
from datetime import datetime
import os

def normalize_perpetual_symbol(exchange: str, symbol: str) -> str:
    """
    Normalizes perpetual futures contract symbols across exchanges to BASE/QUOTE format.
    Examples:
        BINANCE:BTCUSDT -> BTC/USDT
        OKX:BTC-USDT-SWAP -> BTC/USDT
        BYBIT:BTCUSDT -> BTC/USDT
        DERIBIT:BTC-PERPETUAL -> BTC/USD
    """
    exchange = exchange.upper()
    
    if exchange == "BINANCE":
        quote_currencies = ["USDT", "BUSD", "USD", "USDC"]
        for quote in quote_currencies:
            if symbol.endswith(quote):
                base = symbol[:-len(quote)]
                return f"{base}/{quote}"
    
    elif exchange == "OKX":
        if "-SWAP" in symbol:
            # Handle OKX format: BASE-QUOTE-SWAP
            parts = symbol.split("-")
            if len(parts) == 3:
                base, quote, _ = parts
                return f"{base}/{quote}"
        else:
            # Handle OKX spot/futures format: BASE-QUOTE
            parts = symbol.split("-")
            if len(parts) == 2:
                base, quote = parts
                return f"{base}/{quote}"
    
    elif exchange == "BYBIT":
        quote_currencies = ["USDT", "USD", "USDC"]
        for quote in quote_currencies:
            if symbol.endswith(quote):
                base = symbol[:-len(quote)]
                return f"{base}/{quote}"
    
    elif exchange == "DERIBIT":
        if "-PERPETUAL" in symbol:
            base = symbol.split("-")[0]
            return f"{base}/USD"
    
    # If no matching format found, log for investigation
    logging.warning(f"Could not normalize symbol: {exchange}:{symbol}")
    return symbol

def update_normalized_symbols(connection_string: str) -> None:
    logging.basicConfig(level=logging.INFO)
    logger = logging.getLogger(__name__)
    
    tables = ['funding_rates', 'instruments', 'market_data_1m', 'mark_prices']
    
    try:
        conn = psycopg2.connect(connection_string)
        
        with conn:
            with conn.cursor() as cur:
                for table in tables:
                    start_time = datetime.now()
                    logger.info(f"Processing {table}...")
                    
                    # Update all existing normalized symbols
                    cur.execute(f"""
                        SELECT DISTINCT symbol, exchange 
                        FROM {table}
                    """)
                    rows = cur.fetchall()
                    
                    if not rows:
                        logger.info(f"No symbols to update in {table}")
                        continue
                    
                    # Create updates list
                    updates = []
                    for symbol, exchange in rows:
                        normalized = normalize_perpetual_symbol(exchange, symbol)
                        updates.append((normalized, symbol, exchange))
                        if len(updates) <= 5:
                            logger.info(f"Normalizing {exchange}:{symbol} -> {normalized}")
                    
                    # Execute batch update
                    execute_batch(cur, f"""
                        UPDATE {table}
                        SET 
                            normalized_symbol = %s,
                            updated_at = CURRENT_TIMESTAMP
                        WHERE symbol = %s AND exchange = %s
                    """, updates, page_size=1000)
                    
                    logger.info(f"Updated {len(updates)} rows in {table}")
                    
        logger.info("All tables processed successfully")
                    
    except Exception as e:
        logger.error(f"Error updating normalized symbols: {str(e)}")
        raise
    finally:
        conn.close()

if __name__ == "__main__":
    # Database connection parameters from environment variables
    db_params = {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }
    
    # Construct connection string
    CONNECTION_STRING = f"postgresql://{db_params['user']}:{db_params['password']}@{db_params['host']}:{db_params['port']}/{db_params['dbname']}"
    
    update_normalized_symbols(CONNECTION_STRING)
