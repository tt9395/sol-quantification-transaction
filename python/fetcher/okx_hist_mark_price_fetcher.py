from okx.MarketData import MarketAPI
from okx.PublicData import PublicAPI
from datetime import datetime, timedelta
from typing import Dict, List, Optional, Generator, Any
import logging
import psycopg2
from psycopg2.extras import execute_batch
from decimal import Decimal
import time

class OKXHistoricalMarkPriceFetcher:
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, passphrase: str = None,
                 batch_size: int = 100, rate_limit_per_second: int = 5):
        """Initialize the historical mark price fetcher."""
        self.client = MarketAPI(api_key=api_key, api_secret_key=api_secret, 
                              passphrase=passphrase, flag='0')
        self.public_client = PublicAPI(api_key=api_key, api_secret_key=api_secret,
                                     passphrase=passphrase, flag='0')
        self.db_params = db_params
        self.batch_size = batch_size
        self.rate_limit_delay = 1.0 / rate_limit_per_second
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        """Configure logging"""
        logger = logging.getLogger('OKXHistoricalMarkPrices')
        logger.setLevel(logging.DEBUG)
        handler = logging.StreamHandler()
        formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
        handler.setFormatter(formatter)
        logger.addHandler(handler)
        return logger

    def _normalize_symbol(self, symbol: str) -> str:
        """Normalize symbol name from OKX format to target format.
        Example: 'BAT-USDT-SWAP' -> 'BAT/USDT'"""
        base_quote = symbol.replace('-SWAP', '').split('-')
        if len(base_quote) >= 2:
            return f"{base_quote[0]}/{base_quote[1]}"
        return symbol

    def _get_instruments(self) -> List[str]:
        """Fetch all available SWAP instruments"""
        try:
            self.logger.info("Fetching available SWAP instruments from OKX")
            result = self.public_client.get_instruments(instType="SWAP")
            
            if not result or 'code' not in result or result['code'] != '0':
                self.logger.error(f"Invalid response when fetching instruments: {result}")
                raise Exception(f"Failed to get instruments: {result}")
            
            all_swap_instruments = [
                inst['instId'] for inst in result['data']
            ]
            
            self.logger.info(f"Found {len(all_swap_instruments)} SWAP instruments")
            return all_swap_instruments
        except Exception as e:
            self.logger.error(f"Error fetching instruments: {e}")
            raise

    def _safe_decimal_convert(self, value: Any, default: Optional[Decimal] = None) -> Optional[Decimal]:
        """Safely convert a value to Decimal"""
        if value is None:
            return default
        try:
            return Decimal(str(value).strip())
        except (DecimalException, ValueError, TypeError) as e:
            self.logger.error(f"Error converting {value} to Decimal: {e}")
            return default

    def _fetch_historical_mark_prices_for_instrument(
            self, instrument: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """Fetch historical mark prices for a single instrument."""
        self.logger.info(f"Fetching historical mark prices for {instrument}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_prices_fetched = 0
        
        while current_time < end_time:
            try:
                start_ms = int(current_time.timestamp() * 1000)
                end_ms = int(min(current_time + timedelta(days=1), end_time).timestamp() * 1000)
                
                result = self.client.get_mark_price_candlesticks(
                    instId=instrument,
                    bar='1H',
                    before=str(start_ms),
                    after=str(end_ms),
                    limit='100'
                )
                
                if result and result.get('code') == '0' and result.get('data'):
                    for candle in result['data']:
                        timestamp = datetime.fromtimestamp(int(candle[0]) / 1000)
                        mark_price = self._safe_decimal_convert(candle[4])
                        
                        price_data = {
                            'symbol': instrument,
                            'normalized_symbol': self._normalize_symbol(instrument),
                            'exchange': 'OKX',
                            'market_type': 'PERPETUAL',
                            'timestamp': timestamp,
                            'mark_price': mark_price
                        }
                        total_prices_fetched += 1
                        yield price_data
                
                current_time += timedelta(days=1)
                time.sleep(self.rate_limit_delay)
                
            except Exception as e:
                self.logger.error(f"Error fetching historical mark prices for {instrument}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical mark prices for {instrument}. Total prices: {total_prices_fetched}")

    def bulk_insert_mark_prices(self, prices: List[Dict]) -> None:
        """Insert historical mark prices into mark_prices table."""
        insert_query = """
            INSERT INTO mark_prices (
                symbol, normalized_symbol, exchange, market_type, 
                timestamp, mark_price
            ) VALUES (%s, %s, %s, %s, %s, %s)
            ON CONFLICT (symbol, exchange, timestamp, market_type) 
            DO UPDATE SET 
                mark_price = EXCLUDED.mark_price,
                normalized_symbol = EXCLUDED.normalized_symbol,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        try:
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    execute_batch(cur, insert_query, 
                        [(
                            price['symbol'],
                            price['normalized_symbol'],
                            price['exchange'],
                            price['market_type'],
                            price['timestamp'],
                            price['mark_price']
                        ) for price in prices],
                        page_size=self.batch_size
                    )
                conn.commit()
                self.logger.info(f"Successfully inserted {len(prices)} historical mark prices")
        except Exception as e:
            self.logger.error(f"Error inserting historical mark prices: {e}")
            raise

    def fetch_all_historical_mark_prices(
            self, start_time: datetime, end_time: datetime, 
            symbols: Optional[List[str]] = None) -> None:
        """Fetch and store historical mark prices for all instruments."""
        self.logger.info("Starting historical mark prices fetch")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        instruments = symbols if symbols else self._get_instruments()
        self.logger.info(f"Fetching historical mark prices for {len(instruments)} instruments")
        
        batch = []
        total_prices_processed = 0
        
        for instrument_index, instrument in enumerate(instruments, 1):
            try:
                self.logger.info(f"Processing instrument {instrument_index}/{len(instruments)}: {instrument}")
                
                for price in self._fetch_historical_mark_prices_for_instrument(
                        instrument, start_time, end_time):
                    batch.append(price)
                    total_prices_processed += 1
                    
                    if len(batch) >= self.batch_size:
                        self.bulk_insert_mark_prices(batch)
                        batch = []
                        
            except Exception as e:
                self.logger.error(f"Error processing instrument {instrument}: {e}")
                continue
                
        if batch:
            self.bulk_insert_mark_prices(batch)
        
        self.logger.info(f"Completed historical mark prices fetch. Total prices processed: {total_prices_processed}")
