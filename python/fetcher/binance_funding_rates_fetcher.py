import psycopg2
import logging
import os
from decimal import Decimal
from base_binance_fetcher import BaseBinanceFetcher
from datetime import datetime
from binance.um_futures import UMFutures
from typing import List, Dict

class BinanceFundingRateFetcher(BaseBinanceFetcher):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, api_secret: str = None):
        super().__init__(db_params, api_key, api_secret)
        self.client = UMFutures(key=self.api_key, secret=self.api_secret)

    def fetch_data(self) -> List[Dict]:
        """Fetch current funding rates for all perpetual futures"""
        try:
            funding_rates = self.client.mark_price()
            return [
                {
                    'symbol': rate['symbol'],
                    'funding_rate': Decimal(str(rate['lastFundingRate'])),
                    'next_funding_time': datetime.fromtimestamp(rate['nextFundingTime'] / 1000),
                    'timestamp': datetime.fromtimestamp(rate['time'] / 1000)
                }
                for rate in funding_rates
                if 'lastFundingRate' in rate
            ]
        except Exception as e:
            self.logger.error(f"Error fetching funding rates: {e}")
            raise

    def insert_data(self, rates: List[Dict]) -> None:
        """Insert funding rates into database"""
        insert_query = """
            INSERT INTO funding_rates 
                (symbol, exchange, timestamp, funding_rate, next_funding_time)
            VALUES 
                (%s, 'BINANCE', %s, %s, %s)
            ON CONFLICT (symbol, exchange, timestamp) 
            DO UPDATE SET 
                funding_rate = EXCLUDED.funding_rate,
                next_funding_time = EXCLUDED.next_funding_time,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        try:
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    for rate in rates:
                        cur.execute(insert_query, (
                            rate['symbol'],
                            rate['timestamp'],
                            rate['funding_rate'],
                            rate['next_funding_time']
                        ))
                    conn.commit()
                    self.logger.info(f"Successfully inserted {len(rates)} funding rates")
        except Exception as e:
            self.logger.error(f"Error inserting funding rates: {e}")
            raise
