import logging
import psycopg2
import time
from binance.spot import Spot
from datetime import datetime
from decimal import Decimal
from typing import List, Dict, Tuple
from base_binance_fetcher import BaseBinanceFetcher

class BinanceSpotPriceFetcher(BaseBinanceFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, api_secret: str = None, rate_limit_per_second: int = 5):
        super().__init__(db_params, api_key, api_secret)
        self.client = Spot(api_key=self.api_key, api_secret=self.api_secret)
        self.rate_limit_per_second = rate_limit_per_second
        self.rate_limit_delay = 1.0 / self.rate_limit_per_second
        self.logger.info(f"Initialized BinanceSpotPriceFetcher with {len(db_params)} database parameters and rate limit of {rate_limit_per_second} calls per second")

    def _get_perpetual_symbols(self) -> List[str]:
        """Get list of perpetual symbols from database"""
        query = """
            SELECT DISTINCT symbol 
            FROM funding_rates 
            WHERE exchange = 'BINANCE' 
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

    def _convert_perp_to_spot_symbol(self, perp_symbol: str) -> Tuple[str, str]:
        """
        Convert perpetual future symbol to spot symbol and normalized symbol
        Returns (spot_symbol, normalized_symbol)
        Example: 'BTCUSDT' -> ('BTC/USDT', 'BTC-USDT')
        """
        quote_assets = ['USDT', 'BUSD', 'USD', 'USDC']
        
        for quote in quote_assets:
            if perp_symbol.endswith(quote):
                base = perp_symbol[:-len(quote)]
                spot_symbol = f"{base}{quote}"
                normalized_symbol = f"{base}-{quote}"
                return spot_symbol, normalized_symbol
        
        return None, None

    def fetch_data(self) -> List[Dict]:
        """Fetch spot prices for all relevant symbols"""
        try:
            symbols = self._get_perpetual_symbols()
            prices = []
            
            self.logger.info(f"Starting to fetch spot prices for {len(symbols)} symbols")
            
            for perp_symbol in symbols:
                try:
                    spot_symbol, normalized_symbol = self._convert_perp_to_spot_symbol(perp_symbol)
                    if not spot_symbol:
                        self.logger.warning(f"Could not convert perpetual symbol {perp_symbol} to spot symbol")
                        continue

                    self.logger.info(f"Fetching spot price for {perp_symbol} (spot: {spot_symbol})")

                    ticker = self.client.ticker_price(symbol=spot_symbol)
                    price_data = {
                        'symbol': spot_symbol,  # Store actual exchange symbol
                        'normalized_symbol': normalized_symbol,
                        'price': Decimal(str(ticker['price'])),
                        'timestamp': datetime.utcnow()
                    }
                    prices.append(price_data)
                    self.logger.debug(f"Fetched spot price for {perp_symbol} (spot: {spot_symbol}): {price_data['price']}")
                    
                    # Respect rate limits
                    time.sleep(self.rate_limit_delay)
                except Exception as e:
                    self.logger.warning(f"Failed to fetch spot price for {perp_symbol}: {e}")
                    continue
            
            self.logger.info(f"Successfully fetched spot prices for {len(prices)} out of {len(symbols)} symbols")
            return prices
        except Exception as e:
            self.logger.error(f"Error fetching spot prices: {e}")
            raise

    def insert_data(self, prices: List[Dict]) -> None:
        """Insert spot prices into database"""
        insert_query = """
            INSERT INTO market_data_1m 
                (symbol, normalized_symbol, exchange, timestamp, bid_price, ask_price, 
                 bid_size, ask_size, market_type)
            VALUES 
                (%s, %s, 'BINANCE', %s, %s, %s, NULL, NULL, 'SPOT')
            ON CONFLICT (symbol, exchange, timestamp, market_type) 
            DO UPDATE SET 
                bid_price = EXCLUDED.bid_price,
                ask_price = EXCLUDED.ask_price,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        try:
            self.logger.info(f"Starting to insert {len(prices)} spot prices into database")
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    successful_inserts = 0
                    for price in prices:
                        try:
                            cur.execute(insert_query, (
                                price['symbol'],
                                price['normalized_symbol'],
                                price['timestamp'],
                                price['price'],
                                price['price']
                            ))
                            successful_inserts += 1
                            self.logger.debug(f"Inserted spot price for {price['symbol']}: {price['price']}")
                        except Exception as insert_error:
                            self.logger.warning(f"Failed to insert price for {price['symbol']}: {insert_error}")
                    
                    conn.commit()
                    self.logger.info(f"Successfully inserted {successful_inserts} out of {len(prices)} spot prices")
        except Exception as e:
            self.logger.error(f"Error inserting spot prices: {e}")
            raise
