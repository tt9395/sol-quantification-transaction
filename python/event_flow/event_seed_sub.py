import asyncio
import json
import logging
import websockets
from typing import Set, Dict, Any, Optional
from websockets.exceptions import WebSocketException

from config import config
from db import TokenDatabase
from sub_base import BaseSubscriber
from ws_manager import WebSocketManager

logger = logging.getLogger(__name__)

class TokenCreationSubscriber(BaseSubscriber):
    def __init__(
            self,
            db: TokenDatabase,
            ws_manager: WebSocketManager,
    ):
        super().__init__(ws_manager)
        self.db = db

    def _get_uri(self) -> str:
        return config.ws.token_creation_uri

    async def _handle_connect(self) -> None:
        """Handle token creation subscription"""
        # Subscribe to token creation events
        payload = {
            "method": "subscribeNewToken",
        }
        logger.info("Subscribing to token creation events")
        await self.ws_manager.send(json.dumps(payload))

    async def _handle_message(self, message: str):
        event_data = json.loads(message)

        # Skip subscription confirmation
        if "message" in event_data and "Successfully subscribed" in event_data["message"]:
            logger.info("Token creation subscription confirmed")
            return

        if event_data["txType"] != "create":
            return

        logger.info(f"Received token creation message:\n{json.dumps(event_data, indent=2)}")

        try:
            required_fields = [
                "signature", "mint", "traderPublicKey", "txType",
                "initialBuy", "bondingCurveKey", "vTokensInBondingCurve",
                "vSolInBondingCurve", "marketCapSol",
                "name", "symbol", "uri"
            ]

            # Verify required fields
            missing_fields = [field for field in required_fields if field not in event_data]
            if missing_fields:
                logger.error(f"Missing required fields: {missing_fields}")
                return

            self.db.upsert_token_creation(event_data)
            logger.info(f"Processed token creation event for mint: {event_data['mint']}")

        except Exception as e:
            logger.error(f"Error processing token creation event: {str(e)}")
            logger.error(f"Event data: {event_data}")
