import logging
import psycopg2
from typing import Dict
from abc import ABC, abstractmethod

class BaseBinanceFetcher(ABC):
    def __init__(self, db_params: Dict[str, str], api_key: str = None, api_secret: str = None):
        self.db_params = db_params
        self.api_key = api_key
        self.api_secret = api_secret
        self.logger = self._setup_logger()

    def _setup_logger(self) -> logging.Logger:
        logger = logging.getLogger(self.__class__.__name__)
        logger.setLevel(logging.INFO)
        if not logger.handlers:
            handler = logging.StreamHandler()
            formatter = logging.Formatter('%(asctime)s - %(name)s - %(levelname)s - %(message)s')
            handler.setFormatter(formatter)
            logger.addHandler(handler)
        return logger

    @abstractmethod
    def fetch_data(self):
        """Fetch data from Binance API"""
        pass

    @abstractmethod
    def insert_data(self, data):
        """Insert data into database"""
        pass

    def run(self) -> None:
        """Main execution method"""
        try:
            data = self.fetch_data()
            self.insert_data(data)
        except Exception as e:
            self.logger.error(f"Error in main execution: {e}")
            raise
