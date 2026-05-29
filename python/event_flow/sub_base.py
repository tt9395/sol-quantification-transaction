import asyncio
import json
import logging
from db import TokenDatabase
from ws_manager import WebSocketManager

logger = logging.getLogger(__name__)

class BaseSubscriber:
    def __init__(self, ws_manager: WebSocketManager):
        self.ws_manager = ws_manager
        self._running = False
        
        # Register handlers
        ws_manager.add_message_handler(self._handle_message)
        ws_manager.add_connect_handler(self._handle_connect)
        
    async def _handle_message(self, message: str):
        """Handle incoming messages - to be implemented by subclasses"""
        raise NotImplementedError
        
    async def _handle_connect(self):
        """Handle new connections - to be implemented by subclasses"""
        raise NotImplementedError
        
    async def start(self):
        """Start the subscriber"""
        self._running = True
        
    async def stop(self):
        """Stop the subscriber"""
        self._running = False
