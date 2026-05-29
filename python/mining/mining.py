import pandas as pd
import os
import numpy as np
import psycopg2
from psycopg2.extras import execute_values
from datetime import datetime, timedelta
import logging
from typing import Tuple, Optional
from contextlib import contextmanager

class DatabaseConnection:
    def __init__(self, dbname: str, user: str, password: str, host: str, port: str):
        self.dbname = dbname
        self.user = user
        self.password = password
        self.host = host
        self.port = port

    @contextmanager
    def get_cursor(self):
        """Context manager for database connections."""
        conn = psycopg2.connect(
            dbname=self.dbname,
            user=self.user,
            password=self.password,
            host=self.host,
            port=self.port
        )
        try:
            yield conn.cursor()
            conn.commit()
        except Exception as e:
            conn.rollback()
            raise e
        finally:
            conn.close()

class FundingArbitrageMiner:
    def __init__(self, db_connection: DatabaseConnection):
        """Initialize the miner with database connection."""
        self.db = db_connection
        self.logger = logging.getLogger(self.__class__.__name__)

    def fetch_funding_rates(self, lookback_days: int = 7) -> pd.DataFrame:
        """Fetch recent funding rates from database using psycopg2."""
        query = """
            SELECT 
                timestamp,
                exchange,
                normalized_symbol,
                funding_rate,
                next_funding_time
            FROM funding_rates 
            WHERE timestamp >= NOW() - INTERVAL %s
            AND exchange IN ('BINANCE', 'OKX')
        """
        
        try:
            with self.db.get_cursor() as cur:
                cur.execute(query, (f'{lookback_days} days',))
                columns = [desc[0] for desc in cur.description]
                data = cur.fetchall()
                
            df = pd.DataFrame(data, columns=columns)
            self.logger.info(f"Fetched {len(df)} funding rate records")
            self.logger.info(f"Exchange distribution:\n{df['exchange'].value_counts()}")
            return df
        except Exception as e:
            self.logger.error(f"Error fetching funding rates: {e}")
            raise

    def fetch_liquid_pairs(self) -> pd.DataFrame:
        """Fetch liquid trading pairs using psycopg2."""
        query = """
            SELECT normalized_symbol
            FROM cross_exchange_liquid_pairs_hist
            ORDER BY LEAST(binance_volume, okx_volume) DESC
        """
        
        try:
            with self.db.get_cursor() as cur:
                cur.execute(query)
                columns = [desc[0] for desc in cur.description]
                data = cur.fetchall()
                
            return pd.DataFrame(data, columns=columns)
        except Exception as e:
            self.logger.error(f"Error fetching liquid pairs: {e}")
            raise

    def align_funding_rates(self, df: pd.DataFrame, freq: str = '1h') -> pd.DataFrame:
        """Align funding rates across exchanges using forward filling."""
        self.logger.info(f"Aligning funding rates with frequency {freq}")
        
        # Calculate data freshness before alignment
        df['timestamp'] = pd.to_datetime(df['timestamp'])
        latest_timestamp = df['timestamp'].max()
        old_data_threshold = pd.Timedelta(hours=8)
        
        # Check for old data points
        old_data = df[latest_timestamp - df['timestamp'] > old_data_threshold]
        if not old_data.empty:
            self.logger.warning(
                f"Found {len(old_data)} data points older than 8 hours:\n"
                f"Exchange distribution: {old_data['exchange'].value_counts().to_dict()}\n"
                f"Symbol distribution: {old_data['normalized_symbol'].value_counts().head().to_dict()}\n"
                f"Oldest timestamp: {old_data['timestamp'].min()}"
            )
        
        # Create flags for original data points and store original timestamps
        df['is_original'] = True
        df['original_timestamp'] = df['timestamp']
        
        # Perform alignment while keeping original flags and timestamps
        df_aligned = (df.set_index('timestamp')
                     .groupby(['exchange', 'normalized_symbol'])
                     .resample(freq)
                     .agg({
                         'funding_rate': 'ffill',
                         'is_original': 'first',
                         'original_timestamp': 'first'
                     }))

        df_aligned = df_aligned.reset_index()

        # Pivot the data including original flags and timestamps
        df_wide = df_aligned.pivot(
            index=['timestamp', 'normalized_symbol'],
            columns='exchange',
            values=['funding_rate', 'is_original', 'original_timestamp']
        ).reset_index()

        # Flatten multi-level columns
        df_wide.columns = [f"{col[0]}_{col[1]}" if col[1] else col[0] 
                          for col in df_wide.columns]
        
        return df_wide

    def calculate_arbitrage_opportunities(
        self,
        df_aligned: pd.DataFrame,
        min_funding_diff: float = 0.0001,
        funding_periods_per_day: int = 3,
        max_data_age_hours: int = 8
       ) -> pd.DataFrame:
        """Calculate arbitrage opportunities and their APY."""
        # Create a copy at the start to avoid chained indexing
        df_aligned = df_aligned.copy()
        
        current_time = df_aligned['timestamp']
        
        # Calculate ages
        df_aligned.loc[:, 'binance_age_hours'] = (
            (current_time - pd.to_datetime(df_aligned['original_timestamp_BINANCE']))
            .dt.total_seconds() / 3600
        )
        df_aligned.loc[:, 'okx_age_hours'] = (
            (current_time - pd.to_datetime(df_aligned['original_timestamp_OKX']))
            .dt.total_seconds() / 3600
        )
        
        # Filter out opportunities with stale data
        mask_fresh = (
            (df_aligned['binance_age_hours'] <= max_data_age_hours) &
            (df_aligned['okx_age_hours'] <= max_data_age_hours)
        )
        df_aligned = df_aligned[mask_fresh].copy()
        
        if df_aligned.empty:
            self.logger.warning("All data points filtered out due to age > 8 hours!")
            return pd.DataFrame()
            
        # Calculate funding rate difference and APY
        df_aligned.loc[:, 'funding_diff'] = (
            df_aligned['funding_rate_OKX'] - df_aligned['funding_rate_BINANCE']
        )
        
        days_per_year = 365
        df_aligned.loc[:, 'apy'] = (
            df_aligned['funding_diff'] * 
            days_per_year * 
            funding_periods_per_day * 
            100
        )
        
        df_aligned.loc[:, 'long_exchange'] = np.where(
            df_aligned['funding_diff'] < 0,
            'OKX',
            'BINANCE'
        )
        df_aligned.loc[:, 'short_exchange'] = np.where(
            df_aligned['funding_diff'] < 0,
            'BINANCE',
            'OKX'
        )
        
        # Filter opportunities
        mask_opportunities = abs(df_aligned['funding_diff']) >= min_funding_diff
        opportunities = df_aligned[mask_opportunities].copy()
        
        # Format data freshness info using apply to handle row-wise operations
        def format_freshness(row):
            return (
                f"BN: {'✓' if row['is_original_BINANCE'] else '×'} "
                f"({row['funding_rate_BINANCE']:.6f}, "
                f"{row['binance_age_hours']:.1f}h old), "
                f"OKX: {'✓' if row['is_original_OKX'] else '×'} "
                f"({row['funding_rate_OKX']:.6f}, "
                f"{row['okx_age_hours']:.1f}h old)"
            )
        
        opportunities.loc[:, 'data_freshness'] = opportunities.apply(format_freshness, axis=1)
        
        # Clean up columns
        opportunities = opportunities.drop([
            'is_original_BINANCE', 'is_original_OKX',
            'original_timestamp_BINANCE', 'original_timestamp_OKX',
            'binance_age_hours', 'okx_age_hours'
        ], axis=1)
        
        opportunities.loc[:, 'abs_apy'] = abs(opportunities['apy'])
        opportunities = opportunities.sort_values(
            'abs_apy', ascending=False
        ).drop('abs_apy', axis=1)
        
        return opportunities

    def save_opportunities(self, opportunities: pd.DataFrame) -> None:
        """Save arbitrage opportunities using psycopg2 execute_values."""
        if opportunities.empty:
            self.logger.info("No opportunities to save")
            return
            
        # Filter latest opportunities
        to_save = opportunities[
            opportunities['timestamp'] == opportunities['timestamp'].max()
        ].copy()
        
        print("\nOpportunities with data freshness:")
        print(to_save[['timestamp', 'normalized_symbol', 'long_exchange', 
                       'short_exchange', 'apy', 'data_freshness']].to_string())
        
        # Prepare data for insertion
        columns = ['timestamp', 'normalized_symbol', 'long_exchange', 
                  'short_exchange', 'funding_rate_diff', 'apy']
        
        values = [
            (
                row['timestamp'],
                row['normalized_symbol'],
                row['long_exchange'],
                row['short_exchange'],
                row['funding_diff'],
                row['apy']
            )
            for _, row in to_save.iterrows()
        ]
        
        insert_query = """
            INSERT INTO arbitrage_opportunities 
            (timestamp, normalized_symbol, long_exchange, short_exchange, 
             funding_rate_diff, opportunity_score)
            VALUES %s
        """
        
        try:
            with self.db.get_cursor() as cur:
                execute_values(cur, insert_query, values)
            self.logger.info(f"Saved {len(values)} opportunities to database")
        except Exception as e:
            self.logger.error(f"Error saving opportunities: {e}")
            raise

    def run_mining(
        self,
        lookback_days: int = 7,
        min_funding_diff: float = 0.0001,
        freq: str = '1h',
        max_data_age_hours: int = 8
    ) -> pd.DataFrame:
        """Run the complete mining process."""
        liquid_pairs = self.fetch_liquid_pairs()
        funding_rates = self.fetch_funding_rates(lookback_days)
        
        # Log data quality metrics
        latest_timestamp = funding_rates['timestamp'].max()
        exchanges_latest = funding_rates[
            funding_rates['timestamp'] > latest_timestamp - pd.Timedelta(hours=max_data_age_hours)
        ]['exchange'].unique()
        
        if len(exchanges_latest) < 2:
            self.logger.warning(
                f"Missing recent data from some exchanges. "
                f"Only found data from: {exchanges_latest} in last {max_data_age_hours} hours"
            )
        
        funding_rates = funding_rates[
            funding_rates['normalized_symbol'].isin(liquid_pairs['normalized_symbol'])
        ]
        
        aligned_rates = self.align_funding_rates(funding_rates, freq)
        opportunities = self.calculate_arbitrage_opportunities(
            aligned_rates,
            min_funding_diff,
            max_data_age_hours=max_data_age_hours
        )
        
        self.save_opportunities(opportunities)
        return opportunities

def get_db_config():
    """Retrieve database connection parameters from environment variables"""
    return {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }

def main():
    # Database configuration
    db_config = get_db_config()
    logging.basicConfig(
        level=logging.INFO,
        format='%(asctime)s - %(name)s - %(levelname)s - %(message)s',
    )
    logger = logging.getLogger(__name__)
    
    try:
        # Initialize database connection and miner
        db_connection = DatabaseConnection(**db_config)
        miner = FundingArbitrageMiner(db_connection)
        
        # Run mining process
        opportunities = miner.run_mining(
            lookback_days=7,
            min_funding_diff=0.0001,
            freq='1h',
            max_data_age_hours=8
        )
        
        # Print top opportunities
        pd.set_option('display.float_format', '{:.6f}'.format)
        print("\nTop 5 Current Arbitrage Opportunities:")
        latest = opportunities[
            opportunities['timestamp'] == opportunities['timestamp'].max()
        ]
        print(latest.head().to_string())
        
    except Exception as e:
        logger.error(f"Mining process failed: {e}")
        raise

if __name__ == "__main__":
    main()
