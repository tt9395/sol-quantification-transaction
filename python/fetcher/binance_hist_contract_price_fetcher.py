from binance.um_futures import UMFutures
from datetime import datetime, timedelta
from typing import Dict, List, Optional, Generator
from decimal import Decimal
from base_binance_hist_fetcher import BaseHistoricalFetcher

class BinanceHistoricalPriceFetcher(BaseHistoricalFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, batch_size: int = 100,
                 rate_limit_per_second: int = 5):
        super().__init__(db_params, api_key, api_secret, batch_size, rate_limit_per_second)
        self.client = UMFutures(key=api_key, secret=api_secret)

    def _get_instruments(self) -> List[str]:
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

    def _fetch_historical_prices_for_instrument(
            self, symbol: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """Fetch historical 1-minute candle data for a single instrument."""
        self.logger.info(f"Fetching historical prices for {symbol}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_candles_fetched = 0
        
        while current_time < end_time:
            try:
                start_ms = int(current_time.timestamp() * 1000)
                # Binance limits: 1000 candles per request
                end_ms = int(min(current_time + timedelta(minutes=1000), end_time).timestamp() * 1000)
                
                result = self.client.klines(
                    symbol=symbol,
                    interval='1m',
                    startTime=start_ms,
                    endTime=end_ms,
                    limit=1000
                )
                
                if result:
                    for candle in result:
                        # Binance kline format:
                        # [Open time, Open, High, Low, Close, Volume, Close time, ...]
                        candle_time = datetime.fromtimestamp(candle[0] / 1000)
                        price_data = {
                            'symbol': symbol,
                            'normalized_symbol': self._normalize_symbol(symbol),
                            'timestamp': candle_time,
                            'bid_price': self._safe_decimal_convert(candle[4]),  # Using close as bid
                            'ask_price': self._safe_decimal_convert(candle[4]),  # Using close as ask
                            'bid_size': self._safe_decimal_convert(candle[5]),  # Volume
                            'ask_size': self._safe_decimal_convert(candle[5])   # Volume
                        }
                        total_candles_fetched += 1
                        yield price_data
                
                current_time += timedelta(minutes=1000)
                self._respect_rate_limit()
                
            except Exception as e:
                self.logger.error(f"Error fetching historical prices for {symbol}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical prices for {symbol}. Total candles: {total_candles_fetched}")

    def bulk_insert_historical_prices(self, prices: List[Dict]) -> None:
        """Insert historical prices in batches."""
        insert_query = """
            INSERT INTO market_data_1m 
                (symbol, normalized_symbol, exchange, timestamp, bid_price, ask_price, 
                 bid_size, ask_size, market_type)
            VALUES 
                (%s, %s, 'BINANCE', %s, %s, %s, %s, %s, 'PERPETUAL')
            ON CONFLICT (symbol, exchange, timestamp, market_type) 
            DO UPDATE SET 
                bid_price = EXCLUDED.bid_price,
                ask_price = EXCLUDED.ask_price,
                bid_size = EXCLUDED.bid_size,
                ask_size = EXCLUDED.ask_size,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        data_rows = [(
            price['symbol'],
            price['normalized_symbol'],
            price['timestamp'],
            price['bid_price'],
            price['ask_price'],
            price['bid_size'],
            price['ask_size']
        ) for price in prices]
        
        self._execute_batch_insert(insert_query, data_rows)

    def fetch_all_historical_prices(
            self, start_time: datetime, end_time: datetime, 
            symbols: Optional[List[str]] = None) -> None:
        """Fetch and store historical prices for all instruments."""
        self.logger.info("Starting historical price fetch")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        instruments = symbols if symbols else self._get_instruments()
        self.logger.info(f"Fetching historical prices for {len(instruments)} instruments")
        
        batch = []
        total_candles_processed = 0
        
        for instrument_index, instrument in enumerate(instruments, 1):
            try:
                self.logger.info(f"Processing instrument {instrument_index}/{len(instruments)}: {instrument}")
                
                for price in self._fetch_historical_prices_for_instrument(
                        instrument, start_time, end_time):
                    batch.append(price)
                    total_candles_processed += 1
                    
                    if len(batch) >= self.batch_size:
                        self.bulk_insert_historical_prices(batch)
                        batch = []
                        
            except Exception as e:
                self.logger.error(f"Error processing instrument {instrument}: {e}")
                continue
                
        if batch:
            self.bulk_insert_historical_prices(batch)
        
        self.logger.info(f"Completed historical price fetch. Total candles processed: {total_candles_processed}")
