import psycopg2
from datetime import datetime
from typing import List, Dict
import logging
import os
import json
from decimal import Decimal
from okx.PublicData import PublicAPI
import time

class OKXFundingRateFetcher:
    def __init__(self, db_params: Dict[str, str], api_key: str = None, api_secret: str = None, passphrase: str = None):
        """
        Initialize the funding rate fetcher with database and API credentials.
        
        :param db_params: Dictionary containing database connection parameters
        :param api_key: OKX API key (optional for public endpoints)
        :param api_secret: OKX API secret (optional for public endpoints)
        :param passphrase: OKX API passphrase (optional for public endpoints)
        """
        # Flag=0 for production, flag=1 for demo
        self.client = PublicAPI(api_key=api_key, api_secret_key=api_secret, 
                              passphrase=passphrase, flag='0')
        self.db_params = db_params
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        """Configure logging"""
        logger = logging.getLogger('OKXFundingRates')
        logger.setLevel(logging.DEBUG)
        handler = logging.StreamHandler()
        formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
        handler.setFormatter(formatter)
        logger.addHandler(handler)
        return logger

    def _safe_decimal_convert(self, value, default=None) -> Decimal:
        """Safely convert a value to Decimal"""
        if value is None:
            return default
        try:
            # Handle potential scientific notation
            if isinstance(value, str):
                # Remove any whitespace
                value = value.strip()
            # Convert to string first to handle any numeric types safely
            return Decimal(str(value))
        except (InvalidOperation, ValueError, TypeError) as e:
            self.logger.error(f"Error converting {value} to Decimal: {e}")
            return default

    def get_funding_rates(self) -> List[Dict]:
        """Fetch current funding rates for all perpetual futures"""
        try:
            # Get all SWAP instruments
            self.logger.debug("Fetching SWAP instruments...")
            instruments_result = self.client.get_instruments(instType="SWAP")

            # Log the raw instruments response
            self.logger.debug(f"Raw instruments response: {json.dumps(instruments_result, indent=2)}")
            
            if not instruments_result or 'code' not in instruments_result or instruments_result['code'] != '0':
                raise Exception(f"Failed to get instruments: {instruments_result}")

            funding_rates = []
            current_time = int(time.time() * 1000)  # Current timestamp in milliseconds

            # Log number of instruments found
            self.logger.debug(f"Found {len(instruments_result.get('data', []))} instruments")

            for instrument in instruments_result['data']:
                self.logger.debug(f"Processing instrument: {instrument['instId']}")

                # Log instrument details
                self.logger.debug(f"Instrument details: {json.dumps(instrument, indent=2)}")
                
                # Get funding rate for each instrument
                result = self.client.get_funding_rate(instId=instrument['instId'])

                # Log raw funding rate response
                self.logger.debug(f"Funding rate response for {instrument['instId']}: {json.dumps(result, indent=2)}")
                
                if result and 'code' in result and result['code'] == '0' and result['data']:
                    rate_data = result['data'][0]

                    # Log raw values before conversion
                    self.logger.debug(f"Raw funding rate value: {rate_data.get('fundingRate')}")
                    self.logger.debug(f"Raw next funding rate value: {rate_data.get('nextFundingRate')}")

                    predicted_rate = Decimal(str(rate_data['nextFundingRate'])) if 'nextFundingRate' in rate_data and rate_data['nextFundingRate'] != '' else None
                    funding_rates.append({
                        'symbol': instrument['instId'],
                        'funding_rate': Decimal(str(rate_data['fundingRate'])),
                        'next_funding_time': datetime.fromtimestamp(int(rate_data['nextFundingTime']) / 1000),
                        'timestamp': datetime.fromtimestamp(current_time / 1000),
                        'predicted_rate': predicted_rate,
                    })
                
                # Add small delay to avoid hitting rate limits
                time.sleep(0.1)

            self.logger.info(f"Successfully fetched {len(funding_rates)} funding rates")
            return funding_rates

        except Exception as e:
            self.logger.error(f"Error fetching funding rates: {e}")
            raise

    def insert_funding_rates(self, rates: List[Dict]) -> None:
        """
        Insert funding rates into the database
        
        :param rates: List of dictionaries containing funding rate data
        """
        insert_query = """
            INSERT INTO funding_rates 
                (symbol, exchange, timestamp, funding_rate, next_funding_time, predicted_rate)
            VALUES 
                (%s, 'OKX', %s, %s, %s, %s)
            ON CONFLICT (symbol, exchange, timestamp) 
            DO UPDATE SET 
                funding_rate = EXCLUDED.funding_rate,
                next_funding_time = EXCLUDED.next_funding_time,
                predicted_rate = EXCLUDED.predicted_rate,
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
                            rate['next_funding_time'],
                            rate['predicted_rate']
                        ))
                    conn.commit()
                    self.logger.info(f"Successfully inserted {len(rates)} funding rates")
        except Exception as e:
            self.logger.error(f"Error inserting funding rates: {e}")
            raise

    def run(self) -> None:
        """Main execution method"""
        try:
            rates = self.get_funding_rates()
            self.insert_funding_rates(rates)
        except Exception as e:
            self.logger.error(f"Error in main execution: {e}")
            raise

def main():
    # Database connection parameters
    db_params = {
        'dbname': os.getenv('DB_NAME'),
        'user': os.getenv('DB_USER'),
        'password': os.getenv('DB_PASSWORD'),
        'host': os.getenv('DB_HOST'),
        'port': os.getenv('DB_PORT', '5432')
    }
    
    # Optional OKX API credentials
    api_key = os.getenv('OKX_API_KEY')
    api_secret = os.getenv('OKX_API_SECRET')
    passphrase = os.getenv('OKX_PASSPHRASE')
    
    fetcher = OKXFundingRateFetcher(db_params, api_key, api_secret, passphrase)
    fetcher.run()

if __name__ == "__main__":
    main()
