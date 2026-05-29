import psycopg2
from binance.um_futures import UMFutures
from datetime import datetime, date
from typing import List, Dict
import logging
import os
from decimal import Decimal

def normalize_perpetual_symbol(symbol: str) -> str:
    """Normalize Binance perpetual symbol to BASE/QUOTE format"""
    quote_currencies = ["USDT", "BUSD", "USD", "USDC"]
    for quote in quote_currencies:
        if symbol.endswith(quote):
            base = symbol[:-len(quote)]
            return f"{base}/{quote}"
    logging.warning(f"Could not normalize Binance symbol: {symbol}")
    return symbol

class BinanceFutureInstrumentsFetcher:
    def __init__(self, db_params: Dict[str, str], api_key: str = None, api_secret: str = None):
        self.client = UMFutures(key=api_key, secret=api_secret)
        self.db_params = db_params
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        logger = logging.getLogger('BinanceFutureInstruments')
        logger.setLevel(logging.DEBUG)
        return logger

    def get_exchange_info(self) -> List[Dict]:
        """Fetch contract specifications for all perpetual futures"""
        self.logger.info("Starting to fetch exchange information for perpetual futures")
        try:
            exchange_info = self.client.exchange_info()
            perpetual_symbols = [
                {
                    'symbol': symbol['symbol'],
                    'normalized_symbol': normalize_perpetual_symbol(symbol['symbol']),
                    'tick_size': Decimal(str([filt['tickSize'] for filt in symbol['filters'] 
                                           if filt['filterType'] == 'PRICE_FILTER'][0])),
                    'contract_size': Decimal('1'),
                }
                for symbol in exchange_info['symbols']
                if symbol['contractType'] == 'PERPETUAL'
            ]
            self.logger.info(f"Found {len(perpetual_symbols)} perpetual futures contracts")
            return perpetual_symbols
        except Exception as e:
            self.logger.error(f"Critical error fetching exchange info: {e}", exc_info=True)
            raise

    def get_24h_ticker(self) -> List[Dict]:
        """Fetch 24-hour trading statistics"""
        self.logger.info("Starting to fetch 24-hour trading statistics")
        try:
            tickers = self.client.ticker_24hr_price_change()
            ticker_data = [
                {
                    'symbol': ticker['symbol'],
                    'trading_volume': Decimal(str(ticker['volume'])),
                    'open_interest': Decimal(str(ticker.get('openInterest', 0))),
                }
                for ticker in tickers
            ]
            self.logger.info(f"Retrieved 24h ticker data for {len(ticker_data)} symbols")
            return ticker_data
        except Exception as e:
            self.logger.error(f"Critical error fetching 24h ticker data: {e}", exc_info=True)
            raise

    def get_fee_rates(self) -> Dict[str, Decimal]:
        """Get trading fee rates - using standard Binance tier 1 fees"""
        return {
            'maker_fee': Decimal('0.0002'),
            'taker_fee': Decimal('0.0004')
        }

    def insert_instruments(self, instruments: List[Dict]) -> None:
        """Insert instrument data into the database"""
        insert_query = """
            INSERT INTO instruments 
                (symbol, normalized_symbol, exchange, date, trading_volume, open_interest, 
                 contract_size, tick_size, maker_fee, taker_fee, is_active, market_type)
            VALUES 
                (%s, %s, 'BINANCE', %s, %s, %s, %s, %s, %s, %s, %s, 'PERPETUAL')
            ON CONFLICT (symbol, exchange, date, market_type) 
            DO UPDATE SET 
                normalized_symbol = EXCLUDED.normalized_symbol,
                trading_volume = EXCLUDED.trading_volume,
                open_interest = EXCLUDED.open_interest,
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
                            instrument['open_interest'],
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
        self.logger.info("Starting Binance Future Instruments Fetcher")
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
                        **fees
                    })
            
            self.logger.info(f"Prepared {len(instruments)} instruments for database insertion")
            self.insert_instruments(instruments)
            self.logger.info("Binance Future Instruments Fetcher completed successfully")
        except Exception as e:
            self.logger.error(f"Critical error in main execution: {e}", exc_info=True)
            raise
