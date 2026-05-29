import websockets
import logging
import asyncio
from ws_manager import WebSocketManager

logger = logging.getLogger(__name__)

class CallStaticWSManager(WebSocketManager):
    """Extended WebSocket manager for CallStatic API with authentication"""
    
    def __init__(self, uri: str, api_key: str, reconnect_interval: float = 10.0):
        super().__init__(uri)
        self.api_key = api_key
        self.reconnect_interval = reconnect_interval
        
    async def _connect(self):
        """Override to add authentication headers"""
        headers = {
            "Authorization": f"Bearer {self.api_key}"
        }
        
        while self._running:
            try:
                logger.info(
                    f"Attempting WebSocket connection to {self.uri} with headers: {headers}"
                )
                async with websockets.connect(
                        self.uri,
                        additional_headers=headers,
                        ping_interval=None,
                        ping_timeout=None,
                ) as websocket:
                    self._ws = websocket
                    logger.info("CallStatic WebSocket connection established")
                    
                    # Run connect handlers
                    for handler in self._connect_handlers:
                        try:
                            await handler()
                        except Exception as e:
                            logger.error(f"Error in connect handler: {str(e)}")
                            
                    # Process messages
                    async for message in websocket:
                        for handler in self._message_handlers:
                            try:
                                await handler(message)
                            except Exception as e:
                                logger.error(f"Error in message handler: {str(e)}")
            except Exception as e:
                error_msg = str(e)
                if isinstance(e, websockets.exceptions.InvalidHandshake) and hasattr(e, 'response'):
                    try:
                        response = e.response
                        if response.body:
                            error_msg = response.body.decode('utf-8')
                    except Exception:
                        pass
                    
                logger.error(f"CallStatic WebSocket error: {error_msg}")
                logger.info(f"Reconnecting in {self.reconnect_interval} seconds")
                await asyncio.sleep(self.reconnect_interval)
            finally:
                self._ws = None
