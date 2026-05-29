import psycopg2
from datetime import datetime, timedelta
from typing import Any, List, Dict, Optional, Generator
import logging
import os
import json
from decimal import Decimal
from okx.PublicData import PublicAPI
import time
from psycopg2.extras import execute_batch

class OKXHistoricalFundingRateFetcher:
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, passphrase: str = None,
                 batch_size: int = 100, rate_limit_per_second: int = 5):
        """
        Initialize the historical funding rate fetcher.
        
        :param db_params: Database connection parameters
        :param api_key: OKX API key
        :param api_secret: OKX API secret
        :param passphrase: OKX API passphrase
        :param batch_size: Number of records to insert in one batch
        :param rate_limit_per_second: Maximum API calls per second
        """
        self.client = PublicAPI(api_key=api_key, api_secret_key=api_secret, 
                              passphrase=passphrase, flag='0')
        self.db_params = db_params
        self.batch_size = batch_size
        self.rate_limit_delay = 1.0 / rate_limit_per_second
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        """Configure logging"""
        logger = logging.getLogger('OKXHistoricalFundingRates')
        logger.setLevel(logging.DEBUG)
        handler = logging.StreamHandler()
        formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
        handler.setFormatter(formatter)
        logger.addHandler(handler)
        return logger

    def _get_instruments(self) -> List[str]:
        """Fetch all available SWAP instruments"""
        try:
            self.logger.info("Fetching available SWAP instruments from OKX")
            result = self.client.get_instruments(instType="SWAP")
            
            if not result or 'code' not in result or result['code'] != '0':
                self.logger.error(f"Invalid response when fetching instruments: {result}")
                raise Exception(f"Failed to get instruments: {result}")
            
            all_swap_instruments = [
                inst['instId'] for inst in result['data']
            ]
            
            self.logger.info(f"Found {len(all_swap_instruments)} SWAP instruments")
            self.logger.debug(f"SWAP instruments: {all_swap_instruments}")
            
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

    def _fetch_historical_rates_for_instrument(
            self, instrument: str, 
            start_time: datetime, 
            end_time: datetime,
    ) -> Generator[Dict, None, None]:
        """
        Fetch historical funding rates for a single instrument within the date range.
        
        :param instrument: Trading pair symbol
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :yields: Dictionary containing funding rate data
        """
        self.logger.info(f"Fetching historical funding rates for {instrument}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_rates_fetched = 0
        
        while current_time < end_time:
            try:
                # Convert to millisecond timestamp
                after = int(current_time.timestamp() * 1000)
                before = int(min(current_time + timedelta(days=7), end_time).timestamp() * 1000)
                
                self.logger.debug(f"Fetching rates for {instrument} from {after} to {before}")
                
                # Note: the meaning of 'before' and 'after' is reversed in the API
                # See https://www.okx.com/docs-v5/en/#trading-account-rest-api-get-positions-history
                result = self.client.funding_rate_history(
                    instId=instrument,
                    before=str(after),
                    after=str(before),
                    limit='100'
                )

                self.logger.debug(f"Raw API response: {result}")
                
                if result and 'code' in result and result['code'] == '0' and result['data']:
                    for rate in result['data']:
                        funding_time = datetime.fromtimestamp(int(rate['fundingTime']) / 1000)
                        rate_data = {
                            'symbol': instrument,
                            'timestamp': funding_time,
                            'funding_rate': self._safe_decimal_convert(rate['fundingRate']),
                            'realized_rate': self._safe_decimal_convert(rate.get('realizedRate')),
                        }
                        total_rates_fetched += 1
                        yield rate_data
                
                # Move to next time window
                current_time += timedelta(days=7)
                
                # Respect rate limits
                time.sleep(self.rate_limit_delay)
                
            except Exception as e:
                self.logger.error(f"Error fetching historical rates for {instrument}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical rates for {instrument}. Total rates: {total_rates_fetched}")

    def bulk_insert_historical_rates(self, rates: List[Dict]) -> None:
        """
        Insert historical funding rates in batches.
        
        :param rates: List of funding rate dictionaries
        """
        insert_query = """
            INSERT INTO funding_rates 
                (symbol, exchange, timestamp, funding_rate, realized_rate)
            VALUES 
                (%s, 'OKX', %s, %s, %s)
            ON CONFLICT (symbol, exchange, timestamp) 
            DO UPDATE SET 
                funding_rate = EXCLUDED.funding_rate,
                realized_rate = EXCLUDED.realized_rate,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        try:
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    execute_batch(cur, insert_query, 
                        [(
                            rate['symbol'],
                            rate['timestamp'],
                            rate['funding_rate'],
                            rate['realized_rate']
                        ) for rate in rates],
                        page_size=self.batch_size
                    )
                conn.commit()
                self.logger.info(f"Successfully inserted {len(rates)} historical funding rates")
        except Exception as e:
            self.logger.error(f"Error inserting historical funding rates: {e}")
            raise

    def fetch_all_historical_rates(
            self, start_time: datetime, end_time: datetime, 
            symbols: Optional[List[str]] = None) -> None:
        """
        Fetch and store historical funding rates for all instruments or specified symbols.
        
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :param symbols: Optional list of specific symbols to fetch
        """
        self.logger.info(f"Starting historical funding rates fetch")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        instruments = symbols if symbols else self._get_instruments()
        self.logger.info(f"Fetching historical rates for {len(instruments)} instruments")
        
        total_rates_processed = 0
        batch = []
        for instrument_index, instrument in enumerate(instruments, 1):
            try:
                self.logger.info(f"Processing instrument {instrument_index}/{len(instruments)}: {instrument}")
                
                for rate in self._fetch_historical_rates_for_instrument(
                        instrument, start_time, end_time):
                    batch.append(rate)
                    total_rates_processed += 1
                    
                    if len(batch) >= self.batch_size:
                        self.logger.info(f"Inserting batch of {len(batch)} rates")
                        self.bulk_insert_historical_rates(batch)
                        batch = []
                        
            except Exception as e:
                self.logger.error(f"Error processing instrument {instrument}: {e}")
                raise
                
        # Insert any remaining records
        if batch:
            self.logger.info(f"Inserting final batch of {len(batch)} rates")
            self.bulk_insert_historical_rates(batch)
        
        self.logger.info(f"Completed historical funding rates fetch. Total rates processed: {total_rates_processed}")

def main():
    # Database connection parameters
    db_params = {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }
    
    # Optional OKX API credentials
    api_key = os.getenv('OKX_API_KEY')
    api_secret = os.getenv('OKX_API_SECRET')
    passphrase = os.getenv('OKX_PASSPHRASE')
    
    # Example usage
    fetcher = OKXHistoricalFundingRateFetcher(db_params, api_key, api_secret, passphrase)
    
    # Fetch last 30 days of historical data
    end_time = datetime.now()
    start_time = end_time - timedelta(days=30)
    
    fetcher.fetch_all_historical_rates(start_time, end_time)

if __name__ == "__main__":
    main()
