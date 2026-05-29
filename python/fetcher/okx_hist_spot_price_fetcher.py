from datetime import datetime, timedelta
from typing import Dict, List, Generator, Optional
from okx.MarketData import MarketAPI  # Changed from PublicData import
import psycopg2
from psycopg2.extras import execute_batch
import logging
import os
import time
from decimal import Decimal
from base_binance_hist_fetcher import BaseHistoricalFetcher

class OKXHistoricalSpotPriceFetcher(BaseHistoricalFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, 
                 api_secret: str = None, passphrase: str = None,
                 batch_size: int = 100, rate_limit_per_second: int = 5):
        """
        Initialize the historical spot price fetcher.
        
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

    def _get_perpetual_symbols(self) -> List[str]:
        """Get list of perpetual symbols from database"""
        query = """
            SELECT DISTINCT symbol 
            FROM funding_rates 
            WHERE exchange = 'OKX' 
            AND timestamp >= NOW() - INTERVAL '1 day'
        """
        
        try:
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    cur.execute(query)
                    symbols = [row[0] for row in cur.fetchall()]
                    self.logger.info(f"Retrieved {len(symbols)} perpetual symbols from database")
                    return symbols
        except Exception as e:
            self.logger.error(f"Error fetching perpetual symbols: {e}")
            raise

    def _convert_perp_to_spot_symbol(self, perp_symbol: str) -> str | None:
        """
        Convert perpetual future symbol to spot symbol. Returns None if conversion fails.
        
        Examples:
            'BTC-USD-SWAP' -> 'BTC-USDT'
            'ETH-USD-SWAP' -> 'ETH-USDT'
            'SOL-USD-SWAP' -> None (if SOL-USDT spot pair doesn't exist)
            'INVALID' -> None
        
        Args:
            perp_symbol: The perpetual contract symbol (e.g., 'BTC-USD-SWAP')
        
        Returns:
            str | None: The corresponding spot symbol (e.g., 'BTC-USDT') or None if conversion fails
        """
        if not isinstance(perp_symbol, str):
            return None
            
        if not perp_symbol.endswith('-SWAP'):
            return None
            
        # Remove the -SWAP suffix first
        base_symbol = perp_symbol[:-5]
        
        # Check if it follows the expected XXX-USD format
        if not base_symbol.endswith('-USD'):
            return None
            
        # Convert to spot symbol
        return f"{base_symbol[:-4]}-USDT"

    def _fetch_historical_prices_for_symbol(
            self, symbol: str, 
            start_time: datetime, 
            end_time: datetime) -> Generator[Dict, None, None]:
        """
        Fetch historical spot price data for a single symbol within the date range.
        
        :param symbol: Trading pair symbol
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :yields: Dictionary containing price data
        """
        self.logger.info(f"Fetching historical spot prices for {symbol}")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        current_time = start_time
        total_prices_fetched = 0
        
        while current_time < end_time:
            try:
                # Convert to millisecond timestamp
                after = int(current_time.timestamp() * 1000)
                # Fetch in 1-day chunks (1440 minutes)
                before = int(min(current_time + timedelta(days=1), end_time).timestamp() * 1000)
                
                # Note, the before and after are inverted in the OKX API
                result = self.client.get_history_candlesticks(  # Changed from get_candlesticks to get_history_candlesticks
                    instId=symbol,
                    bar='1m',
                    before=str(after),
                    after=str(before),
                    limit='100'
                )

                if result and 'code' in result and result['code'] == '0' and result['data']:
                    for candle in result['data']:
                        # OKX candle data format: [timestamp, open, high, low, close, vol, volCcy]
                        timestamp = datetime.fromtimestamp(int(candle[0]) / 1000)
                        price_data = {
                            'symbol': symbol,
                            'normalized_symbol': self._normalize_symbol(symbol),
                            'timestamp': timestamp,
                            'bid_price': self._safe_decimal_convert(candle[4]),  # Close price
                            'ask_price': self._safe_decimal_convert(candle[4]),  # Close price
                            'bid_size': self._safe_decimal_convert(candle[5]),   # Volume
                            'ask_size': self._safe_decimal_convert(candle[5])    # Volume
                        }
                        total_prices_fetched += 1
                        yield price_data
                
                # Move to next time window
                current_time += timedelta(days=1)
                self._respect_rate_limit()
                
            except Exception as e:
                self.logger.error(f"Error fetching historical prices for {symbol}: {e}")
                raise
        
        self.logger.info(f"Completed fetching historical prices for {symbol}. Total prices: {total_prices_fetched}")

    def bulk_insert_historical_prices(self, prices: List[Dict]) -> None:
        """
        Insert historical spot prices in batches.
        
        :param prices: List of price dictionaries
        """
        insert_query = """
            INSERT INTO market_data_1m 
                (symbol, normalized_symbol, exchange, timestamp, bid_price, ask_price, 
                 bid_size, ask_size, market_type)
            VALUES 
                (%s, %s, 'OKX', %s, %s, %s, %s, %s, 'SPOT')
            ON CONFLICT (symbol, exchange, timestamp, market_type) 
            DO UPDATE SET 
                bid_price = EXCLUDED.bid_price,
                ask_price = EXCLUDED.ask_price,
                bid_size = EXCLUDED.bid_size,
                ask_size = EXCLUDED.ask_size,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        data_rows = [
            (
                price['symbol'],
                price['normalized_symbol'],
                price['timestamp'],
                price['bid_price'],
                price['ask_price'],
                price['bid_size'],
                price['ask_size']
            ) for price in prices
        ]
        
        self._execute_batch_insert(insert_query, data_rows)

    def fetch_historical_prices(
            self, start_time: datetime, end_time: datetime,
            symbols: List[str] = None) -> None:
        """
        Fetch and store historical spot prices for specified symbols or all perpetual symbols.
        
        :param start_time: Start time for historical data
        :param end_time: End time for historical data
        :param symbols: Optional list of symbols to fetch. If None, fetches for all perpetual symbols
        """
        if symbols is None:
            perp_symbols = self._get_perpetual_symbols()
            symbols = []
            for perp_symbol in perp_symbols:
                spot_symbol = self._convert_perp_to_spot_symbol(perp_symbol)
                if spot_symbol:
                    symbols.append(spot_symbol)
                else:
                    self.logger.warning(f"Could not convert perpetual symbol {perp_symbol} to spot symbol")
        
        self.logger.info(f"Starting historical spot price fetch for {len(symbols)} symbols")
        self.logger.info(f"Date range: {start_time} to {end_time}")
        
        total_prices_processed = 0
        batch = []
        
        for symbol_index, symbol in enumerate(symbols, 1):
            try:
                self.logger.info(f"Processing symbol {symbol_index}/{len(symbols)}: {symbol}")
                
                for price in self._fetch_historical_prices_for_symbol(
                        symbol, start_time, end_time):
                    batch.append(price)
                    total_prices_processed += 1
                    
                    if len(batch) >= self.batch_size:
                        self.logger.info(f"Inserting batch of {len(batch)} prices")
                        self.bulk_insert_historical_prices(batch)
                        batch = []
                        
            except Exception as e:
                self.logger.error(f"Error processing symbol {symbol}: {e}")
                continue
                
        # Insert any remaining records
        if batch:
            self.logger.info(f"Inserting final batch of {len(batch)} prices")
            self.bulk_insert_historical_prices(batch)
        
        self.logger.info(f"Completed historical spot price fetch. Total prices processed: {total_prices_processed}")
