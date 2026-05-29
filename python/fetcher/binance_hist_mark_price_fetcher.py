from binance.um_futures import UMFutures
from datetime import datetime, timedelta
from typing import Dict, List, Optional, Generator
from base_binance_hist_fetcher import BaseHistoricalFetcher

class BinanceHistoricalMarkPriceFetcher(BaseHistoricalFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, batch_size: int = 100,
                 rate_limit_per_second: int = 5):
        """Initialize the historical mark price fetcher."""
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

    def _fetch_historical_mark_prices_for_instrument(
            self, symbol: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """Fetch historical mark prices for a single instrument."""
        self.logger.info(f"Fetching historical mark prices for {symbol}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_prices_fetched = 0
        
        while current_time < end_time:
            try:
                start_ms = int(current_time.timestamp() * 1000)
                end_ms = int(min(current_time + timedelta(days=1), end_time).timestamp() * 1000)
                
                # Get 1-minute klines
                klines = self.client.continuous_klines(
                    pair=symbol,
                    contractType='PERPETUAL',
                    interval='1h',
                    startTime=start_ms,
                    endTime=end_ms,
                    limit=1500  # Maximum limit
                )
                
                if klines:
                    for kline in klines:
                        # Kline format: [Open time, Open, High, Low, Close, Volume, Close time, ..., Taker buy vol, Taker buy quote vol]
                        timestamp = datetime.fromtimestamp(kline[0] / 1000)
                        mark_price = self._safe_decimal_convert(kline[4])  # Using close price as mark price
                        
                        price_data = {
                            'symbol': symbol,
                            'normalized_symbol': self._normalize_symbol(symbol),
                            'exchange': 'BINANCE',
                            'market_type': 'PERPETUAL',
                            'timestamp': timestamp,
                            'mark_price': mark_price
                        }
                        total_prices_fetched += 1
                        yield price_data
                
                current_time += timedelta(days=1)
                self._respect_rate_limit()
                
            except Exception as e:
                self.logger.error(f"Error fetching historical mark prices for {symbol}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical mark prices for {symbol}. Total prices: {total_prices_fetched}")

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
        
        data_rows = [(
            price['symbol'],
            price['normalized_symbol'],
            price['exchange'],
            price['market_type'],
            price['timestamp'],
            price['mark_price']
        ) for price in prices]
        
        self._execute_batch_insert(insert_query, data_rows)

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
