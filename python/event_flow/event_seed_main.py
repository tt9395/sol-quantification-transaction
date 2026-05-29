import asyncio
import logging
import signal
from typing import Set
from contextlib import AsyncExitStack

from config import config
from db import DatabaseConnection, TokenDatabase
from event_seed_sub import TokenCreationSubscriber
from ws_manager import WebSocketManager
from event_seed_redis_producer import TokenCreationRedisProducer

# Set up logging
logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)

class Application:
    def __init__(self):
        self.db_conn = DatabaseConnection()
        self.token_db = TokenDatabase(self.db_conn)
        self.exit_stack = AsyncExitStack()
        self.shutdown_event = asyncio.Event()
        
        # Create shared WebSocket manager
        self.ws_manager = WebSocketManager(config.ws.token_creation_uri)
        
        # Initialize subscribers with shared connection
        self.event_seed_sub = TokenCreationSubscriber(
          self.token_db,
          self.ws_manager,
        )
        self.redis_producer = TokenCreationRedisProducer(
          self.ws_manager,
          config
        )

    async def run(self):
        """Run both subscribers concurrently"""
        try:
            # Create background tasks for all components
            ws_task = asyncio.create_task(self.ws_manager.start())
            creation_task = asyncio.create_task(self.event_seed_sub.start())
            redis_producer_task = asyncio.create_task(self.redis_producer.start())
            
            # Combine all tasks into a single task group
            background_tasks = asyncio.gather(
                ws_task,
                creation_task,
                redis_producer_task
            )
            
            # Wait for shutdown signal
            await self.shutdown_event.wait()
            
            # Stop everything
            await self.event_seed_sub.stop()
            await self.trade_sub.stop()
            await self.ws_manager.stop()
            
        except Exception as e:
            logger.error(f"Error running subscribers: {str(e)}")
            raise

def main():
    """Program entry point"""
    try:
        app = Application()
        asyncio.run(app.run())
    except KeyboardInterrupt:
        logger.info("Received keyboard interrupt, shutting down...")
    except Exception as e:
        logger.error(f"Fatal error: {str(e)}")
        raise

if __name__ == "__main__":
    main()
