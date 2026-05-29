from dataclasses import dataclass
from datetime import datetime
from typing import Dict, List, Tuple, Optional
import pandas as pd
import psycopg2
from contextlib import contextmanager
import logging

@dataclass
class TimeRange:
    start_time: datetime
    end_time: datetime

    def __repr__(self):
        start_str = self.start_time.strftime("%Y-%m-%d %H:%M:%S")
        end_str = self.end_time.strftime("%Y-%m-%d %H:%M:%S")
        return f"TimeRange(start={start_str}, end={end_str})"

class DatabaseConnection:
    """Base class for database operations"""
    def __init__(self, db_params: Dict[str, str]):
        self.logger = logging.getLogger(self.__class__.__name__)
        self.db_params = db_params

    @contextmanager
    def get_cursor(self):
        """Context manager for database connections"""
        conn = psycopg2.connect(**self.db_params)
        try:
            yield conn.cursor()
            conn.commit()
        except Exception as e:
            conn.rollback()
            raise e
        finally:
            conn.close()

class LiquidPairsFetcher(DatabaseConnection):
    """Fetch and manage liquid trading pairs"""
    def fetch_current_pairs(self) -> pd.DataFrame:
        """Fetch current liquid pairs from materialized view"""
        query = """
        SELECT 
            normalized_symbol, 
            binance_symbol, 
            okx_symbol,
            binance_volume,
            okx_volume,
            binance_maker_fee,
            binance_taker_fee,
            okx_maker_fee,
            okx_taker_fee
        FROM cross_exchange_liquid_pairs
        """
        with self.get_cursor() as cur:
            cur.execute(query)
            columns = [desc[0] for desc in cur.description]
            data = cur.fetchall()
            return pd.DataFrame(data, columns=columns)

    def fetch_historical_pairs(self, time_range: TimeRange) -> pd.DataFrame:
        """Fetch historical liquid pairs"""
        query = """
        SELECT 
            normalized_symbol, 
            binance_symbol, 
            okx_symbol,
            binance_volume,
            okx_volume,
            binance_maker_fee,
            binance_taker_fee,
            okx_maker_fee,
            okx_taker_fee,
            date
        FROM cross_exchange_liquid_pairs_hist
        WHERE date BETWEEN %s AND %s
        """
        with self.get_cursor() as cur:
            cur.execute(query, (time_range.start_time.date(), time_range.end_time.date()))
            columns = [desc[0] for desc in cur.description]
            data = cur.fetchall()
            return pd.DataFrame(data, columns=columns)

class FundingRateFetcher(DatabaseConnection):
    """Fetch and process funding rate data"""
    def fetch_rates(
        self, 
        exchange: str, 
        symbols: List[str], 
        time_range: TimeRange
    ) -> pd.DataFrame:
        """Fetch funding rates for specific exchange and symbols"""
        placeholders = ','.join(['%s'] * len(symbols))
        query = f"""
        SELECT 
            symbol,
            timestamp,
            funding_rate,
            realized_rate,
            next_funding_time
        FROM funding_rates
        WHERE exchange = %s
        AND symbol IN ({placeholders})
        AND timestamp >= %s
        AND timestamp <= %s
        ORDER BY timestamp DESC
        """
        with self.get_cursor() as cur:
            params = [exchange] + symbols + [time_range.start_time, time_range.end_time]
            cur.execute(query, params)
            columns = [desc[0] for desc in cur.description]
            data = cur.fetchall()
            df = pd.DataFrame(data, columns=columns)
            df['exchange'] = exchange
            return df

class PriceFetcher(DatabaseConnection):
    """Fetch and process price data"""
    def fetch_mark_prices(
        self, 
        exchange: str, 
        symbols: List[str], 
        time_range: TimeRange
    ) -> pd.DataFrame:
        """Fetch mark prices for specific exchange and symbols"""
        placeholders = ','.join(['%s'] * len(symbols))
        query = f"""
        SELECT 
            symbol,
            timestamp,
            mark_price
        FROM mark_prices
        WHERE exchange = %s
        AND symbol IN ({placeholders})
        AND timestamp >= %s
        AND timestamp <= %s
        ORDER BY timestamp DESC
        """
        with self.get_cursor() as cur:
            params = [exchange] + symbols + [time_range.start_time, time_range.end_time]
            cur.execute(query, params)
            columns = [desc[0] for desc in cur.description]
            data = cur.fetchall()
            df = pd.DataFrame(data, columns=columns)
            df['exchange'] = exchange
            return df

    def fetch_market_data(
        self,
        exchange: str,
        symbols: List[str],
        time_range: TimeRange
    ) -> pd.DataFrame:
        """Fetch market data including bid/ask prices"""
        placeholders = ','.join(['%s'] * len(symbols))
        query = f"""
        SELECT 
            symbol,
            timestamp,
            bid_price,
            ask_price,
            bid_size,
            ask_size
        FROM market_data_1m
        WHERE exchange = %s
        AND symbol IN ({placeholders})
        AND timestamp >= %s
        AND timestamp <= %s
        ORDER BY timestamp DESC
        """
        with self.get_cursor() as cur:
            params = [exchange] + symbols + [time_range.start_time, time_range.end_time]
            cur.execute(query, params)
            columns = [desc[0] for desc in cur.description]
            data = cur.fetchall()
            df = pd.DataFrame(data, columns=columns)
            df['exchange'] = exchange
            return df

class DataProcessor:
    """Process and align time series data"""
    @staticmethod
    def resample_and_align(
        df: pd.DataFrame,
        timestamp_col: str = 'timestamp',
        freq: str = '1h'
       ) -> pd.DataFrame:
        """Resample time series data to specified frequency"""
        if df.empty:
            return pd.DataFrame()
        
        try:
            df = df.copy()
            df[timestamp_col] = pd.to_datetime(df[timestamp_col])
            
            # Handle duplicate timestamps by taking the last value
            if df[timestamp_col].duplicated().any():
                df = df.sort_values(timestamp_col).groupby(timestamp_col).last().reset_index()
                
            df = df.set_index(timestamp_col)
            normalized_freq = freq.lower()
            df = df.resample(normalized_freq).ffill()
            return df.reset_index()
        except Exception as e:
            logging.error(f"Error during resampling: {str(e)}")
            raise

    @staticmethod
    def merge_exchange_data(
        df1: pd.DataFrame,
        df2: pd.DataFrame,
        merge_on: str,
        tolerance: str = '1h'
    ) -> pd.DataFrame:
        """Merge two exchange dataframes with time tolerance"""
        return pd.merge_asof(
            df1,
            df2,
            on=merge_on,
            direction='nearest',
            tolerance=pd.Timedelta(tolerance)
        )
