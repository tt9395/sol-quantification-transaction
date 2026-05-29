import asyncio
import websockets
import logging
import json
from typing import Optional
from websockets.exceptions import WebSocketException
from config import config

logger = logging.getLogger(__name__)

class WebSocketManager:
    def __init__(self, uri: str):
        self.uri = uri
        self._ws: Optional[websockets.WebSocketClientProtocol] = None
        self._running = False
        self._message_handlers = []
        self._connect_handlers = []
        
    def add_message_handler(self, handler):
        """Add a callback to handle incoming messages"""
        self._message_handlers.append(handler)
        
    def add_connect_handler(self, handler):
        """Add a callback to run when connection is established"""
        self._connect_handlers.append(handler)
        
    async def send(self, message: str):
        """Send a message through the websocket"""
        if self._ws:
            # log the message in pretty format
            logger.info(f"Sending message: {json.dumps(json.loads(message), indent=2)}")
            await self._ws.send(message)
        else:
            logger.error("Attempted to send message with no active connection")
            
    async def start(self):
        """Start the WebSocket connection"""
        self._running = True
        await self._connect()
        
    async def stop(self):
        """Stop the WebSocket connection"""
        self._running = False
        if self._ws:
            await self._ws.close()
            
    async def _connect(self):
        """Maintain WebSocket connection with retry logic"""
        while self._running:
            try:
                async with websockets.connect(self.uri) as websocket:
                    self._ws = websocket
                    logger.info("WebSocket connection established")
                    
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
                                
            except WebSocketException as e:
                logger.error(f"WebSocket error: {str(e)}")
                await asyncio.sleep(config.ws.reconnect_interval)
            except Exception as e:
                logger.error(f"Unexpected error: {str(e)}")
                await asyncio.sleep(config.ws.reconnect_interval)
            finally:
                self._ws = None
