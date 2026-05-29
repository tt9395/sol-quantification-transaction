from okx.MarketData import MarketAPI
from okx.PublicData import PublicAPI
from datetime import datetime, timedelta
from typing import Dict, List, Optional, Generator
from decimal import Decimal
from base_binance_hist_fetcher import BaseHistoricalFetcher

class OKXHistoricalPriceFetcher(BaseHistoricalFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, passphrase: str = None,
                 batch_size: int = 100, rate_limit_per_second: int = 5):
        """
        Initialize the OKX historical price fetcher.
        
        :param db_params: Database connection parameters
        :param api_key: OKX API key
        :param api_secret: OKX API secret
        :param passphrase: OKX API passphrase
        :param batch_size: Number of records to insert in one batch
        :param rate_limit_per_second: Maximum API calls per second
        """
        super().__init__(db_params, api_key, api_secret, batch_size, rate_limit_per_second)
        self.client = MarketAPI(api_key=api_key, api_secret_key=api_secret, 
                              passphrase=passphrase, flag='0')
        self.public_client = PublicAPI(api_key=api_key, api_secret_key=api_secret,
                                     passphrase=passphrase, flag='0')

    def _get_instruments(self) -> List[str]:
        """Fetch all available SWAP (perpetual) instruments from OKX."""
        try:
            self.logger.info("Fetching available SWAP instruments from OKX")
            result = self.public_client.get_instruments(instType="SWAP")
            
            if not result or 'code' not in result or result['code'] != '0':
                self.logger.error(f"Invalid response when fetching instruments: {result}")
                raise Exception(f"Failed to get instruments: {result}")
            
            swap_instruments = [
                inst['instId'] for inst in result['data']
                if inst['state'] == 'live'  # Only get active instruments
            ]
            
            self.logger.info(f"Found {len(swap_instruments)} active SWAP instruments")
            return swap_instruments
        except Exception as e:
            self.logger.error(f"Error fetching instruments: {e}")
            raise

    def _normalize_symbol(self, symbol: str) -> str:
        """
        Convert OKX symbol format to normalized format
        Example: 'BTC-USDT-SWAP' -> 'BTC/USDT'
        """
        base_quote = symbol.replace('-SWAP', '').split('-')
        if len(base_quote) >= 2:
            return f"{base_quote[0]}/{base_quote[1]}"
        return symbol

    def _fetch_historical_prices_for_instrument(
            self, symbol: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """
        Fetch historical 1-minute candle data for a single instrument.
        
        :param symbol: Instrument symbol (e.g., 'BTC-USDT-SWAP')
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :yields: Dictionary containing price data
        """
        self.logger.info(f"Fetching historical prices for {symbol}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_candles_fetched = 0
        
        while current_time < end_time:
            try:
                # OKX uses timestamps in milliseconds
                start_ms = str(int(current_time.timestamp() * 1000))
                # OKX allows 100 candles per request for 1m data
                end_ms = str(int(min(
                    current_time + timedelta(minutes=100), 
                    end_time
                ).timestamp() * 1000))
                
                result = self.client.get_candlesticks(
                    instId=symbol,
                    bar='1m',
                    before=start_ms,
                    after=end_ms,
                    limit='100'
                )
                
                if result and result.get('code') == '0' and result.get('data'):
                    for candle in result['data']:
                        # OKX candle format:
                        # [ts, open, high, low, close, vol, volCcy, volCcyQuote, confirm]
                        timestamp = datetime.fromtimestamp(int(candle[0]) / 1000)
                        price_data = {
                            'symbol': symbol,
                            'normalized_symbol': self._normalize_symbol(symbol),
                            'timestamp': timestamp,
                            'bid_price': self._safe_decimal_convert(candle[4]),  # Using close as bid
                            'ask_price': self._safe_decimal_convert(candle[4]),  # Using close as ask
                            'bid_size': self._safe_decimal_convert(candle[5]),  # Volume
                            'ask_size': self._safe_decimal_convert(candle[5])   # Volume
                        }
                        total_candles_fetched += 1
                        yield price_data
                
                current_time += timedelta(minutes=100)
                self._respect_rate_limit()
                
            except Exception as e:
                self.logger.error(f"Error fetching historical prices for {symbol}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical prices for {symbol}. Total candles: {total_candles_fetched}")

    def bulk_insert_historical_prices(self, prices: List[Dict]) -> None:
        """
        Insert historical prices in batches.
        
        :param prices: List of price dictionaries to insert
        """
        insert_query = """
            INSERT INTO market_data_1m 
                (symbol, normalized_symbol, exchange, timestamp, bid_price, ask_price, 
                 bid_size, ask_size, market_type)
            VALUES 
                (%s, %s, 'OKX', %s, %s, %s, %s, %s, 'PERPETUAL')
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
        """
        Fetch and store historical prices for all instruments.
        
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :param symbols: Optional list of specific symbols to fetch
        """
        self.logger.info("Starting historical price fetch for OKX")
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
        
        self.logger.info(f"Completed historical price fetch for OKX. Total candles processed: {total_candles_processed}")
