import asyncio
import logging
import os
from contextlib import AsyncExitStack

from config import config
from db import DatabaseConnection, TokenDatabase
from callstatic_sub import CallStaticTradeSubscriber
from callstatic_ws_manager import CallStaticWSManager
from event_stream_pq_writer import ParquetWriter
from batch_pq import BatchParquetWriter
from event_stream_redis_producer import RedisProducer

logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)

class TradeEventsService:
    def __init__(self):
        self.db_conn = DatabaseConnection()
        self.token_db = TokenDatabase(self.db_conn)
        self.shutdown_event = asyncio.Event()
        
        # Create CallStatic WebSocket manager
        self.ws_manager = CallStaticWSManager(
            config.callstatic.uri,
            os.getenv("CALLSTATIC_API_KEY", "")
        )
        
        # Initialize trade subscriber
        self.trade_sub = CallStaticTradeSubscriber(
            self.token_db,
            self.ws_manager
        )

        # Initialize parquet writer
        writer = BatchParquetWriter(
            output_dir='/usr/share/nginx/html/token_trade_events',
            file_prefix='trade_events',
            max_batch_size=20000,
            timestamp_column='created_at'
        )

        self.pq_writer = ParquetWriter(
            writer,
            self.ws_manager
        )
        
        # Initialize Redis producer
        self.redis_producer = RedisProducer(
            self.ws_manager,
            config,
        )

    async def run(self):
        """Run trade events service"""
        try:
            # Start all components
            tasks = [
                asyncio.create_task(self.ws_manager.start()),
                asyncio.create_task(self.trade_sub.start()),
                asyncio.create_task(self.redis_producer.start())
            ]

            asyncio.gather(*tasks)
            
            # Wait for shutdown signal
            await self.shutdown_event.wait()
            
        except Exception as e:
            logger.error(f"Error running trade events service: {str(e)}")
            raise
        finally:
            await self._shutdown()

    async def _shutdown(self):
        """Clean shutdown of all components"""
        try:
            await self.trade_sub.stop()
            await self.pq_writer.stop()
            await self.ws_manager.stop()
            self.db_conn.close()
            logger.info("Trade events service shutdown complete")
        except Exception as e:
            logger.error(f"Error during shutdown: {str(e)}")

def main():
    """Program entry point"""
    try:
        service = TradeEventsService()
        asyncio.run(service.run())
    except KeyboardInterrupt:
        logger.info("Received keyboard interrupt, shutting down...")
    except Exception as e:
        logger.error(f"Fatal error: {str(e)}")
        raise

if __name__ == "__main__":
    main()
