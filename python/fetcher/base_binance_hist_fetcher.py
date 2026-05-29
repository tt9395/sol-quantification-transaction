import logging
from typing import Dict, List, Any, Optional
from decimal import Decimal
import psycopg2
from psycopg2.extras import execute_batch
import time

class BaseHistoricalFetcher:
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, batch_size: int = 100,
                 rate_limit_per_second: int = 5):
        """
        Base class for historical data fetchers.
        
        :param db_params: Database connection parameters
        :param api_key: Binance API key
        :param api_secret: Binance API secret
        :param batch_size: Number of records to insert in one batch
        :param rate_limit_per_second: Maximum API calls per second
        """
        self.db_params = db_params
        self.api_key = api_key
        self.api_secret = api_secret
        self.batch_size = batch_size
        self.rate_limit_delay = 1.0 / rate_limit_per_second
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        """Configure logging"""
        logger = logging.getLogger(self.__class__.__name__)
        logger.setLevel(logging.INFO)
        
        if not logger.handlers:
            handler = logging.StreamHandler()
            formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
            handler.setFormatter(formatter)
            logger.addHandler(handler)
            
        return logger

    def _safe_decimal_convert(self, value: Any, default: Optional[Decimal] = None) -> Optional[Decimal]:
        """Safely convert a value to Decimal"""
        if value is None:
            return default
        try:
            return Decimal(str(value))
        except (ValueError, TypeError) as e:
            self.logger.error(f"Error converting {value} to Decimal: {e}")
            return default

    def _normalize_symbol(self, symbol: str) -> str:
        """
        Convert exchange symbol to normalized format
        Example: 'BTCUSDT' -> 'BTC-USDT'
        """
        quote_assets = ['USDT', 'BUSD', 'USD', 'USDC']
        
        for quote in quote_assets:
            if symbol.endswith(quote):
                base = symbol[:-len(quote)]
                return f"{base}/{quote}"
        
        return symbol  # Return original if no matching quote asset

    def _execute_batch_insert(self, query: str, data_rows: List[tuple]) -> None:
        """Execute a batch insert with error handling"""
        try:
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    execute_batch(cur, query, data_rows, page_size=self.batch_size)
                conn.commit()
                self.logger.info(f"Successfully inserted {len(data_rows)} records")
        except Exception as e:
            self.logger.error(f"Error executing batch insert: {e}")
            raise

    def _respect_rate_limit(self) -> None:
        """Sleep to respect API rate limits"""
        time.sleep(self.rate_limit_delay)
