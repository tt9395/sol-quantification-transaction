import pandas as pd
import logging
import os
from datetime import datetime, timedelta
from typing import Optional
from token_copycat_features import TokenCopycatFeatureCalculator
from db import DatabaseConnection

class TokenCopycatFeatureJob:
    def __init__(self, look_back_minutes: int = 5, batch_size: int = 1000):
        self.logger = logging.getLogger(self.__class__.__name__)
        self.look_back_minutes = look_back_minutes
        self.batch_size = batch_size

    def fetch_recent_token_creation_events(self) -> pd.DataFrame:
        """Fetch token creation events from the last N minutes."""
        query = """
        SELECT 
            mint,
            token_name,
            trader_public_key,
            created_at
        FROM token_creation_events
        WHERE created_at >= NOW() - INTERVAL '%s minutes'
        ORDER BY created_at ASC
        """
        with DatabaseConnection().get_cursor() as cursor:
            cursor.execute(query, (self.look_back_minutes,))
            df = pd.DataFrame(cursor.fetchall(), columns=[
                'mint', 'token_name', 'trader_public_key', 'created_at'
            ])
            self.logger.info(f"Fetched {len(df)} recent token creation events")
            return df

    def process_recent_tokens(self) -> None:
        """Process tokens from recent time window."""
        try:
            df = self.fetch_recent_token_creation_events()
            if df.empty:
                self.logger.info("No new tokens to process")
                return

            calculator = TokenCopycatFeatureCalculator(batch_size=self.batch_size)
            features_df = calculator.calculate_features(df)
            calculator.save_features(features_df)
            self.logger.info(f"Successfully processed {len(features_df)} tokens")
            
        except Exception as e:
            self.logger.error(f"Error processing recent tokens: {str(e)}")
            raise

def main():
    logging.basicConfig(
        level=logging.INFO,
        format='%(asctime)s - %(name)s - %(levelname)s - %(message)s'
    )
    job = TokenCopycatFeatureJob(
        look_back_minutes=int(os.getenv('LOOK_BACK_MINUTES', '5')),
        batch_size=int(os.getenv('BATCH_SIZE', '1000'))
    )
    job.process_recent_tokens()

if __name__ == "__main__":
    main()
