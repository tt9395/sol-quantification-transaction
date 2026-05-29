from binance.um_futures import UMFutures
from datetime import datetime, timedelta
from typing import Dict, List, Optional, Generator
from base_binance_hist_fetcher import BaseHistoricalFetcher

class BinanceHistoricalFundingRateFetcher(BaseHistoricalFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, batch_size: int = 100,
                 rate_limit_per_second: int = 5):
        """Initialize the historical funding rate fetcher."""
        super().__init__(db_params, api_key, api_secret, batch_size, rate_limit_per_second)
        self.client = UMFutures(key=api_key, secret=api_secret)

    def _get_instruments(self) -> List[str]:
        """Fetch all available perpetual futures instruments"""
        try:
            self.logger.info("Fetching available perpetual futures from Binance")
            exchange_info = self.client.exchange_info()
            
            perpetual_symbols = [
                symbol['symbol'] for symbol in exchange_info['symbols']
                if symbol['contractType'] == 'PERPETUAL'
                and symbol['status'] == 'TRADING'
            ]
            
            self.logger.info(f"Found {len(perpetual_symbols)} perpetual futures instruments")
            return perpetual_symbols
        except Exception as e:
            self.logger.error(f"Error fetching instruments: {e}")
            raise

    def _fetch_historical_rates_for_instrument(
            self, symbol: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """Fetch historical funding rates for a single instrument."""
        self.logger.info(f"Fetching historical funding rates for {symbol}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_rates_fetched = 0
        
        while current_time < end_time:
            try:
                start_ms = int(current_time.timestamp() * 1000)
                end_ms = int(min(current_time + timedelta(days=7), end_time).timestamp() * 1000)
                
                result = self.client.funding_rate(
                    symbol=symbol,
                    startTime=start_ms,
                    endTime=end_ms,
                    limit=1000
                )
                
                if result:
                    for rate in result:
                        funding_time = datetime.fromtimestamp(rate['fundingTime'] / 1000)
                        rate_data = {
                            'symbol': symbol,
                            'normalized_symbol': self._normalize_symbol(symbol),
                            'timestamp': funding_time,
                            'funding_rate': self._safe_decimal_convert(rate['fundingRate']),
                            'next_funding_time': datetime.fromtimestamp((rate['fundingTime'] + 8 * 3600 * 1000) / 1000)
                        }
                        total_rates_fetched += 1
                        yield rate_data
                
                current_time += timedelta(days=7)
                self._respect_rate_limit()
                
            except Exception as e:
                self.logger.error(f"Error fetching historical rates for {symbol}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical rates for {symbol}. Total rates: {total_rates_fetched}")

    def bulk_insert_historical_rates(self, rates: List[Dict]) -> None:
        """Insert historical funding rates in batches."""
        insert_query = """
            INSERT INTO funding_rates 
                (symbol, normalized_symbol, exchange, timestamp, funding_rate, next_funding_time)
            VALUES 
                (%s, %s, 'BINANCE', %s, %s, %s)
            ON CONFLICT (symbol, exchange, timestamp) 
            DO UPDATE SET 
                funding_rate = EXCLUDED.funding_rate,
                next_funding_time = EXCLUDED.next_funding_time,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        data_rows = [(
            rate['symbol'],
            rate['normalized_symbol'],
            rate['timestamp'],
            rate['funding_rate'],
            rate['next_funding_time']
        ) for rate in rates]
        
        self._execute_batch_insert(insert_query, data_rows)

    def fetch_all_historical_rates(
            self, start_time: datetime, end_time: datetime, 
            symbols: Optional[List[str]] = None) -> None:
        """Fetch and store historical funding rates for all instruments."""
        self.logger.info("Starting historical funding rates fetch")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        instruments = symbols if symbols else self._get_instruments()
        self.logger.info(f"Fetching historical rates for {len(instruments)} instruments")
        
        batch = []
        total_rates_processed = 0
        
        for instrument_index, instrument in enumerate(instruments, 1):
            try:
                self.logger.info(f"Processing instrument {instrument_index}/{len(instruments)}: {instrument}")
                
                for rate in self._fetch_historical_rates_for_instrument(
                        instrument, start_time, end_time):
                    batch.append(rate)
                    total_rates_processed += 1
                    
                    if len(batch) >= self.batch_size:
                        self.bulk_insert_historical_rates(batch)
                        batch = []
                        
            except Exception as e:
                self.logger.error(f"Error processing instrument {instrument}: {e}")
                continue
                
        if batch:
            self.bulk_insert_historical_rates(batch)
        
        self.logger.info(f"Completed historical funding rates fetch. Total rates processed: {total_rates_processed}")
