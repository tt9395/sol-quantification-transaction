from okx.MarketData import MarketAPI
from okx.PublicData import PublicAPI
import psycopg2
from datetime import datetime, date
from typing import List, Dict
import logging
import os
import json
from decimal import Decimal
import time

def normalize_okx_symbol(symbol: str) -> str:
    """Normalize OKX perpetual symbol to BASE/QUOTE format"""
    if "-SWAP" in symbol:
        parts = symbol.split("-")
        if len(parts) == 3:
            base, quote, _ = parts
            return f"{base}/{quote}"
    logging.warning(f"Could not normalize OKX symbol: {symbol}")
    return symbol

class OKXFutureInstrumentsFetcher:
    def __init__(
            self,
            db_params: Dict[str, str],
            api_key: str = None,
            api_secret: str = None,
            passphrase: str = None,
    ):
        self.public_client = PublicAPI(
            api_key=api_key,
            api_secret_key=api_secret,
            passphrase=passphrase,
            flag='0'
        )
        self.market_client = MarketAPI(
            api_key=api_key,
            api_secret_key=api_secret,
            passphrase=passphrase,
            flag='0'
        )
        self.db_params = db_params
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        logger = logging.getLogger('OKXFutureInstruments')
        logger.setLevel(logging.DEBUG)
        handler = logging.StreamHandler()
        formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
        handler.setFormatter(formatter)
        logger.addHandler(handler)
        return logger

    def get_exchange_info(self) -> List[Dict]:
        """Fetch contract specifications for all perpetual futures"""
        self.logger.info("Starting to fetch exchange information for perpetual futures")
        try:
            result = self.public_client.get_instruments(instType="SWAP")
            if not result or 'code' not in result or result['code'] != '0':
                raise Exception(f"Failed to get instruments: {result}")
                
            perpetual_symbols = [
                {
                    'symbol': symbol['instId'],
                    'normalized_symbol': normalize_okx_symbol(symbol['instId']),
                    'tick_size': Decimal(str(symbol['tickSz'])),
                    'contract_size': Decimal(str(symbol['ctVal'])),
                }
                for symbol in result['data']
                if symbol['state'] == 'live'
            ]
            self.logger.info(f"Found {len(perpetual_symbols)} perpetual futures contracts")
            return perpetual_symbols
        except Exception as e:
            self.logger.error(f"Critical error fetching exchange info: {e}", exc_info=True)
            raise

    def get_24h_ticker(self) -> List[Dict]:
        """Fetch 24-hour trading statistics using MarketData API"""
        self.logger.info("Starting to fetch 24-hour trading statistics")
        try:
            result = self.market_client.get_tickers(instType="SWAP")
            if not result or 'code' not in result or result['code'] != '0':
                raise Exception(f"Failed to get tickers: {result}")

            self.logger.debug(f"Raw 24h ticker response: {json.dumps(result, indent=2)}")
                
            ticker_data = [
                {
                    'symbol': ticker['instId'],
                    'trading_volume': Decimal(str(ticker['volCcy24h'])),
                }
                for ticker in result['data']
            ]
            self.logger.info(f"Retrieved 24h ticker data for {len(ticker_data)} symbols")
            time.sleep(0.1)  # Rate limiting
            return ticker_data
        except Exception as e:
            self.logger.error(f"Critical error fetching 24h ticker data: {e}", exc_info=True)
            raise

    def get_fee_rates(self) -> Dict[str, Decimal]:
        """Get trading fee rates - using standard OKX tier 1 fees"""
        return {
            'maker_fee': Decimal('0.0002'),
            'taker_fee': Decimal('0.0005')
        }

    def insert_instruments(self, instruments: List[Dict]) -> None:
        """Insert instrument data into the database"""
        insert_query = """
            INSERT INTO instruments 
                (symbol, normalized_symbol, exchange, date, trading_volume, 
                 contract_size, tick_size, maker_fee, taker_fee, is_active, market_type)
            VALUES 
                (%s, %s, 'OKX', %s, %s, %s, %s, %s, %s, %s, 'PERPETUAL')
            ON CONFLICT (symbol, exchange, date, market_type) 
            DO UPDATE SET 
                normalized_symbol = EXCLUDED.normalized_symbol,
                trading_volume = EXCLUDED.trading_volume,
                contract_size = EXCLUDED.contract_size,
                tick_size = EXCLUDED.tick_size,
                maker_fee = EXCLUDED.maker_fee,
                taker_fee = EXCLUDED.taker_fee,
                is_active = EXCLUDED.is_active,
                updated_at = CURRENT_TIMESTAMP;
        """
        
        try:
            self.logger.info(f"Preparing to insert {len(instruments)} instruments into database")
            with psycopg2.connect(**self.db_params) as conn:
                with conn.cursor() as cur:
                    for instrument in instruments:
                        cur.execute(insert_query, (
                            instrument['symbol'],
                            instrument['normalized_symbol'],
                            date.today(),
                            instrument['trading_volume'],
                            instrument['contract_size'],
                            instrument['tick_size'],
                            instrument['maker_fee'],
                            instrument['taker_fee'],
                            True
                        ))
                    conn.commit()
                    self.logger.info(f"Successfully inserted {len(instruments)} instruments")
        except Exception as e:
            self.logger.error(f"Critical error inserting instruments: {e}", exc_info=True)
            raise

    def run(self) -> None:
        """Main execution method"""
        self.logger.info("Starting OKX Future Instruments Fetcher")
        try:
            exchange_info = self.get_exchange_info()
            ticker_data = self.get_24h_ticker()
            fees = self.get_fee_rates()
            
            instruments = []
            for info in exchange_info:
                ticker = next((t for t in ticker_data if t['symbol'] == info['symbol']), None)
                if ticker:
                    instruments.append({
                        **info,
                        **ticker,
                        **fees,
                    })
            
            self.logger.info(f"Prepared {len(instruments)} instruments for database insertion")
            self.insert_instruments(instruments)
            self.logger.info("OKX Future Instruments Fetcher completed successfully")
        except Exception as e:
            self.logger.error(f"Critical error in main execution: {e}", exc_info=True)
            raise
