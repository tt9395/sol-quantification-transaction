from dataclasses import dataclass
from datetime import datetime, timedelta
import pandas as pd
import logging
from typing import List, Optional, Dict

from db_components import (
    DatabaseConnection,
    LiquidPairsFetcher,
    FundingRateFetcher,
    PriceFetcher,
    DataProcessor,
    TimeRange
)

class MiningData(DatabaseConnection):
    def __init__(self, db_params: Dict[str, str]):
        super().__init__(db_params)
        self.logger = logging.getLogger(self.__class__.__name__)
        self.pairs_fetcher = LiquidPairsFetcher(db_params)
        self.funding_fetcher = FundingRateFetcher(db_params)
        self.price_fetcher = PriceFetcher(db_params)
        
    def process_time_range(self, time_range: TimeRange, batch_hours: int = 24) -> None:
        """Process and store data for given time range in batches"""
        # Get active pairs for the period
        pairs_df = self.pairs_fetcher.fetch_historical_pairs(time_range)
        if pairs_df.empty:
            self.logger.warning("No liquid pairs found for the period")
            return

        self.logger.info(f"Processing {len(pairs_df)} pairs for {time_range}")

        # Process in batches to manage memory
        current_time = time_range.start_time
        while current_time < time_range.end_time:
            batch_end = min(current_time + timedelta(hours=batch_hours), time_range.end_time)
            batch_range = TimeRange(current_time, batch_end)
            
            self._process_batch(pairs_df, batch_range)
            current_time = batch_end

    def _process_batch(self, pairs_df: pd.DataFrame, time_range: TimeRange) -> None:
        """Process a single time batch"""
        self.logger.info(f"Processing batch {time_range}")
        # Extract symbols
        binance_symbols = pairs_df['binance_symbol'].tolist()
        okx_symbols = pairs_df['okx_symbol'].tolist()

        # Fetch all required data
        data = self._fetch_exchange_data(
            binance_symbols=binance_symbols,
            okx_symbols=okx_symbols,
            time_range=time_range
        )
        
        if not self._validate_data(data):
            self.logger.error(f"Data validation failed for {time_range}")
            return

        self.logger.info(f"Data validation successful for {time_range}")

        # Prepare and store aligned data
        aligned_data = self._align_data(data, pairs_df)
        self._store_data(aligned_data)
        self.logger.info(f"Stored {len(aligned_data)} rows for {time_range}")

    def _fetch_exchange_data(
        self,
        binance_symbols: List[str],
        okx_symbols: List[str],
        time_range: TimeRange
    ) -> Dict[str, pd.DataFrame]:
        """Fetch all required data from both exchanges"""
        return {
            'binance_funding': self.funding_fetcher.fetch_rates('BINANCE', binance_symbols, time_range),
            'okx_funding': self.funding_fetcher.fetch_rates('OKX', okx_symbols, time_range),
            'binance_market': self.price_fetcher.fetch_market_data('BINANCE', binance_symbols, time_range),
            'okx_market': self.price_fetcher.fetch_market_data('OKX', okx_symbols, time_range),
            'binance_mark': self.price_fetcher.fetch_mark_prices('BINANCE', binance_symbols, time_range),
            'okx_mark': self.price_fetcher.fetch_mark_prices('OKX', okx_symbols, time_range)
        }

    def _validate_data(self, data: Dict[str, pd.DataFrame]) -> bool:
        """Validate fetched data"""
        # Check if any dataframe is empty
        for name, df in data.items():
            if df.empty:
                self.logger.error(f"Empty dataframe for {name}")
                return False

        # Print row counts and timestamp range for debugging
        for name, df in data.items():
            if not df.empty:
                print(f"{name}: {len(df)} rows, Sample timestamp range: {df['timestamp'].min()} to {df['timestamp'].max()}")
           
        # Check for required columns
        required_columns = {
            'funding': ['symbol', 'timestamp', 'funding_rate', 'next_funding_time'],
            'market': ['symbol', 'timestamp', 'bid_price', 'ask_price'],
            'mark': ['symbol', 'timestamp', 'mark_price']
        }
        
        for key, df in data.items():
            df_type = next(t for t in required_columns.keys() if t in key)
            for col in required_columns[df_type]:
                if col not in df.columns:
                    self.logger.error(f"Missing column {col} in {key}")
                    return False
        
        return True

    def _align_data(self, data: Dict[str, pd.DataFrame], pairs_df: pd.DataFrame) -> pd.DataFrame:
        """Align and merge all data sources"""
        self.logger.info("Starting data alignment process")
        
        # Resample all dataframes to hourly intervals
        self.logger.info("Resampling dataframes to hourly intervals")
        resampled = {
            key: DataProcessor.resample_and_align(df, freq='1H')
            for key, df in data.items()
        }
        
        # Log resampled dataframe sizes
        for key, df in resampled.items():
            self.logger.info(f"Resampled {key}: {len(df)} rows")
        
        # Merge Binance data
        self.logger.info("Merging Binance data sources")
        binance_merged = pd.merge(
            resampled['binance_funding'],
            resampled['binance_market'],
            on=['symbol', 'timestamp'],
            how='outer'
        )
        binance_merged = pd.merge(
            binance_merged,
            resampled['binance_mark'],
            on=['symbol', 'timestamp'],
            how='outer'
        )
        self.logger.info(f"Binance merged data: {len(binance_merged)} rows")
        
        # Merge OKX data
        self.logger.info("Merging OKX data sources")
        okx_merged = pd.merge(
            resampled['okx_funding'],
            resampled['okx_market'],
            on=['symbol', 'timestamp'],
            how='outer'
        )
        okx_merged = pd.merge(
            okx_merged,
            resampled['okx_mark'],
            on=['symbol', 'timestamp'],
            how='outer'
        )
        self.logger.info(f"OKX merged data: {len(okx_merged)} rows")
        
        # Join exchange data with pairs information
        self.logger.info("Joining Binance data with pairs information")
        final_data = pd.merge(
            binance_merged,
            pairs_df[['normalized_symbol', 'binance_symbol', 'binance_maker_fee', 'binance_taker_fee']],
            left_on='symbol',
            right_on='binance_symbol'
        )
        self.logger.info(f"Binance data with pairs: {len(final_data)} rows")
        
        # Merge with OKX data
        self.logger.info("Merging with OKX data")
        final_data = pd.merge(
            final_data,
            okx_merged,
            left_on=['timestamp', 'normalized_symbol'],
            right_on=['timestamp', 'symbol']
        )
        
        self.logger.info(f"Final aligned data: {len(final_data)} rows")
        
        return final_data

    def _store_data(self, df: pd.DataFrame) -> None:
        """Store aligned data in mining_data table"""
        if df.empty:
            self.logger.warning("No data to store")
            return

        query = """
        INSERT INTO mining_data (
            timestamp, normalized_symbol, binance_symbol, okx_symbol,
            binance_bid_price, binance_ask_price, binance_mark_price,
            binance_funding_rate, binance_next_funding_time,
            binance_maker_fee, binance_taker_fee,
            okx_bid_price, okx_ask_price, okx_mark_price,
            okx_funding_rate, okx_next_funding_time,
            okx_maker_fee, okx_taker_fee
        ) VALUES %s
        ON CONFLICT (timestamp, normalized_symbol) DO UPDATE
        SET
            binance_bid_price = EXCLUDED.binance_bid_price,
            binance_ask_price = EXCLUDED.binance_ask_price,
            binance_mark_price = EXCLUDED.binance_mark_price,
            binance_funding_rate = EXCLUDED.binance_funding_rate,
            binance_next_funding_time = EXCLUDED.binance_next_funding_time,
            okx_bid_price = EXCLUDED.okx_bid_price,
            okx_ask_price = EXCLUDED.okx_ask_price,
            okx_mark_price = EXCLUDED.okx_mark_price,
            okx_funding_rate = EXCLUDED.okx_funding_rate,
            okx_next_funding_time = EXCLUDED.okx_next_funding_time
        """
        
        with self.get_cursor() as cur:
            psycopg2.extras.execute_values(
                cur,
                query,
                df.values.tolist(),
                template=None,
                page_size=100
            )

    def backfill(self, start_time: datetime, end_time: datetime, batch_hours: int = 24) -> None:
        """Backfill historical data"""
        time_range = TimeRange(start_time, end_time)
        self.process_time_range(time_range, batch_hours)

    def update_recent(self, hours: int = 24) -> None:
        """Update recent data"""
        end_time = datetime.utcnow()
        start_time = end_time - timedelta(hours=hours)
        time_range = TimeRange(start_time, end_time)
        self.process_time_range(time_range)
