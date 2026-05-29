import pandas as pd
import logging
from config import config
from datetime import datetime
from typing import Optional, List, Dict
from psycopg2.extras import execute_batch
from contextlib import contextmanager
from db import DatabaseConnection

class TokenCopycatFeatureCalculator:
    def __init__(self, batch_size: int = 1000):
        self.logger = logging.getLogger(self.__class__.__name__)
        self.batch_size = batch_size

    def fetch_token_creation_events(self) -> pd.DataFrame:
        """Fetch all token creation events ordered by creation time."""
        query = """
        SELECT 
            mint,
            token_name,
            trader_public_key,
            created_at
        FROM token_creation_events
        ORDER BY created_at ASC
        """
        db_connection = DatabaseConnection()
        with db_connection.get_cursor() as cursor:
            cursor.execute(query)
            df = pd.DataFrame(cursor.fetchall(), columns=[
                'mint', 'token_name', 'trader_public_key', 'created_at'
            ])
            return df

    def calculate_features(self, df: Optional[pd.DataFrame] = None) -> pd.DataFrame:
        """Calculate copycat features for all tokens."""
        if df is None:
            df = self.fetch_token_creation_events()

        # Initialize results with basic info
        results = []
        
        # Group by token name and process each group
        for token_name, group in df.groupby('token_name'):
            # Sort by creation time to ensure proper sequencing
            group = group.sort_values('created_at')
            
            # Process each token in chronological order
            for idx, row in group.iterrows():
                # Get tokens that existed before this one
                prior_tokens = group[group['created_at'] < row['created_at']]
                
                # Calculate features
                is_original = len(prior_tokens) == 0
                prior_copies = len(prior_tokens)
                position_in_sequence = prior_copies + 1
                
                if is_original:
                    original_token_mint = None
                    time_gap_from_original = None
                else:
                    original_token = group.iloc[0]
                    original_token_mint = original_token['mint']
                    time_gap_from_original = (row['created_at'] - original_token['created_at']).total_seconds()
                
                prior_unique_creators = prior_tokens['trader_public_key'].nunique()
                
                # Create result record
                result = {
                    'mint': row['mint'],
                    'token_name': token_name,
                    'created_at': row['created_at'],
                    'is_original': is_original,
                    'position_in_sequence': position_in_sequence,
                    'prior_copies': prior_copies,
                    'original_token_mint': original_token_mint,
                    'time_gap_from_original': time_gap_from_original,
                    'prior_unique_creators': prior_unique_creators,
                    'calculated_at': datetime.now()
                }
                results.append(result)
        
        return pd.DataFrame(results)

    def save_features(self, features_df: pd.DataFrame) -> None:
        """Save calculated features to database using batch insert."""
        # Convert NaT to None for database compatibility
        features_df = features_df.copy()
        features_df = features_df.replace({pd.NaT: None})
        
        # Convert time_gap seconds to PostgreSQL interval string format
        if 'time_gap_from_original' in features_df.columns:
            features_df['time_gap_from_original'] = features_df['time_gap_from_original'].apply(
                lambda x: f"{x} seconds" if pd.notna(x) else None
            )
    
        insert_query = """
        INSERT INTO token_creation_copycat_features (
            mint,
            token_name,
            created_at,
            is_original,
            position_in_sequence,
            prior_copies,
            original_token_mint,
            time_gap_from_original,
            prior_unique_creators,
            calculated_at
        ) VALUES (
            %(mint)s,
            %(token_name)s,
            %(created_at)s,
            %(is_original)s,
            %(position_in_sequence)s,
            %(prior_copies)s,
            %(original_token_mint)s,
            %(time_gap_from_original)s,
            %(prior_unique_creators)s,
            %(calculated_at)s
        )
        ON CONFLICT (mint) 
        DO UPDATE SET
            calculated_at = EXCLUDED.calculated_at
        """
        
        # Convert DataFrame to list of dictionaries for batch processing
        records = features_df.to_dict('records')
    
        db_connection = DatabaseConnection()
        
        # Process in batches
        for i in range(0, len(records), self.batch_size):
            batch = records[i:i + self.batch_size]
            self.logger.info(f"Processing batch {i//self.batch_size + 1} of {(len(records)-1)//self.batch_size + 1}")
            
            with db_connection.get_cursor() as cursor:
                execute_batch(cursor, insert_query, batch)

    def process_all_tokens(self) -> None:
        """Process all tokens and save features to database."""
        self.logger.info("Fetching token creation events...")
        df = self.fetch_token_creation_events()
        
        self.logger.info(f"Calculating features for {len(df)} tokens...")
        features_df = self.calculate_features(df)
        
        self.logger.info(f"Saving {len(features_df)} feature records to database...")
        self.save_features(features_df)
        self.logger.info("Feature calculation complete!")

def main():
    """Main function to run the feature calculation process."""
    # Configure logging
    logging.basicConfig(
        level=logging.INFO,
        format='%(asctime)s - %(name)s - %(levelname)s - %(message)s',
    )
    calculator = TokenCopycatFeatureCalculator(batch_size=1000)
    calculator.process_all_tokens()

if __name__ == "__main__":
    main()
