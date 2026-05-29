import asyncio
import json
import logging
from typing import Dict, Any
from datetime import datetime

from ws_manager import WebSocketManager
from db import TokenDatabase
from sub_base import BaseSubscriber

logger = logging.getLogger(__name__)

class CallStaticTradeSubscriber(BaseSubscriber):
    def __init__(self, db: TokenDatabase, ws_manager: WebSocketManager):
        super().__init__(ws_manager)
        self.db = db
        
    async def _handle_connect(self):
        """Send initial subscription message"""
        subscribe_message = {
            "type": "Subscribe",
            "payload": {
                "sub_type": "Trade",
                "filter": {}
            }
        }
        await self.ws_manager.send(json.dumps(subscribe_message))

    async def _handle_message(self, message: str):
        """Process incoming trade messages from CallStatic"""
        try:
            # Parse the message
            event_data = json.loads(message)
            logger.debug(f"Received CallStatic trade message:\n{json.dumps(event_data, indent=2)}")

            if event_data.get('data', {}).get('data', None) is None:
                logger.info("Successfully subscribed to CallStatic trade events")
                return

            # Convert to our format
            converted_data = self._convert_trade_format(event_data)
            
            # Save to database
            self.db.save_trade_event(converted_data)
            
        except Exception as e:
            logger.error(f"Error processing CallStatic trade message: {str(e)}")
            logger.error(f"Message content: {message}")

    def _convert_trade_format(self, callstatic_data: Dict[str, Any]) -> Dict[str, Any]:
        """Convert CallStatic trade format to our database format"""
        trade_data = callstatic_data.get('data', {}).get('data', {})

        # Convert millisecond timestamp to datetime
        timestamp_ms = trade_data.get('timestamp')
        created_at = datetime.fromtimestamp(timestamp_ms / 1000)
        
        return {
            'signature': trade_data.get('hash'),
            'mint': trade_data.get('token'),
            'traderPublicKey': trade_data.get('buyer'),
            'txType': 'buy' if trade_data.get('is_buy') else 'sell',
            'tokenAmount': trade_data.get('token_amount'),
            'newTokenBalance': None,  # Not provided by CallStatic
            'bondingCurveKey': None,  # Not provided by CallStatic
            'vTokensInBondingCurve': trade_data.get('virtual_token_reserves'),
            'vSolInBondingCurve': trade_data.get('virtual_sol_reserves'),
            'marketCapSol': trade_data.get('real_sol_reserves'),
            'created_at': created_at,
        }
