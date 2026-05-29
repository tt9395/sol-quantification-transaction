import json
import logging
from typing import Dict, Any, Optional
import redis
from datetime import datetime

from sub_base import BaseSubscriber
from ws_manager import WebSocketManager

logger = logging.getLogger(__name__)

class TradeDataValidationError(Exception):
    """Custom exception for trade data validation failures"""
    pass

class RedisProducer(BaseSubscriber):
    def __init__(
        self, 
        ws_manager: WebSocketManager, 
        config,
        queue_name: str = 'pumpfun_events',
        queue_max_length: int = 1000
    ):
        super().__init__(ws_manager)
        self.redis_client = redis.Redis(
            host=config.redis.host, 
            port=config.redis.port,
            decode_responses=True  # Ensure we get strings back from Redis
        )
        self.queue_name = queue_name
        self.queue_max_length = queue_max_length
        
        # Required fields that must not be None
        self.required_fields = {
            'signature',
            'mint',
            'traderPublicKey',
            'txType',
            'tokenAmount'
        }

    def _validate_trade_data(self, trade_data: Dict[str, Any]) -> None:
        """
        Validate the trade data structure and content.
        Raises TradeDataValidationError if validation fails.
        """
        if not isinstance(trade_data, dict):
            raise TradeDataValidationError(f"Trade data must be a dictionary, got {type(trade_data)}")
        
        if 'data' not in trade_data or not isinstance(trade_data['data'], dict):
            raise TradeDataValidationError("Missing or invalid 'data' field in trade data")
            
        inner_data = trade_data.get('data', {}).get('data', {})
        if not isinstance(inner_data, dict):
            raise TradeDataValidationError("Invalid inner data structure")
            
        # Check for required fields in raw data
        required_raw_fields = {'hash', 'token', 'buyer', 'token_amount'}
        missing_fields = required_raw_fields - set(inner_data.keys())
        if missing_fields:
            raise TradeDataValidationError(f"Missing required fields in raw data: {missing_fields}")

    def _validate_converted_data(self, converted_data: Dict[str, Any]) -> None:
        """
        Validate the converted trade data before sending to Redis.
        Raises TradeDataValidationError if validation fails.
        """
        # Check if all fields are None
        if all(v is None for v in converted_data.values()):
            raise TradeDataValidationError("All fields in converted data are None")
            
        # Check required fields
        missing_required = [field for field in self.required_fields 
                          if converted_data.get(field) is None]
        if missing_required:
            raise TradeDataValidationError(f"Missing required fields: {missing_required}")
            
        # Validate specific field types
        if not isinstance(converted_data['tokenAmount'], (int, float, type(None))):
            raise TradeDataValidationError(f"tokenAmount must be numeric, got {type(converted_data['tokenAmount'])}")
            
        if converted_data['txType'] not in ('buy', 'sell'):
            raise TradeDataValidationError(f"Invalid txType: {converted_data['txType']}")

    def _convert_trade_format(self, callstatic_data: Dict[str, Any]) -> Dict[str, Any]:
        """
        Convert CallStatic trade format to our database format with validation
        Returns converted data or raises TradeDataValidationError
        """
        logger.debug(f"Raw CallStatic data: {json.dumps(callstatic_data, indent=2)}")
        
        # Validate input data structure
        self._validate_trade_data(callstatic_data)
        
        trade_data = callstatic_data.get('data', {}).get('data', {})
        logger.debug(f"Extracted trade_data: {json.dumps(trade_data, indent=2)}")
        
        converted_data = {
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
            'timestamp': trade_data.get('timestamp'),
        }
        
        # Validate converted data
        self._validate_converted_data(converted_data)
        
        logger.debug(f"Converted trade data: {json.dumps(converted_data, indent=2)}")
        return converted_data

    async def _handle_message(self, message: str) -> None:
        """Handle incoming WebSocket messages"""
        try:
            # Parse the message
            logger.debug(f"Received raw message: {message}")
            event_data = json.loads(message)
            
            try:
                converted_data = self._convert_trade_format(event_data)
            except TradeDataValidationError as e:
                logger.warning(f"Skipping invalid trade data: {str(e)}")
                return
                
            # Serialize to JSON
            json_str = json.dumps(converted_data)
            
            # Push to Redis list with LPUSH and trim to max length
            pipe = self.redis_client.pipeline()
            pipe.lpush(self.queue_name, json_str)
            pipe.ltrim(self.queue_name, 0, self.queue_max_length - 1)
            pipe.execute()
            
            logger.debug(f"Successfully pushed event to Redis queue: {self.queue_name}")
            logger.debug(f"Pushed event data: {json_str}")
            
        except json.JSONDecodeError as e:
            logger.error(f"Failed to parse message as JSON: {str(e)}")
        except redis.RedisError as e:
            logger.error(f"Redis operation failed: {str(e)}")
        except Exception as e:
            logger.error(f"Unexpected error processing message: {str(e)}", exc_info=True)

    async def _handle_connect(self) -> None:
        """Handle WebSocket connection events"""
        try:
            # Test Redis connection
            self.redis_client.ping()
            logger.info("Redis producer connected and Redis connection verified")
        except redis.RedisError as e:
            logger.error(f"Redis connection test failed: {str(e)}")
            raise  # Re-raise to prevent operation with bad Redis connection

    def cleanup(self) -> None:
        """Cleanup resources"""
        try:
            self.redis_client.close()
            logger.info("Redis connection closed")
        except Exception as e:
            logger.error(f"Error during cleanup: {str(e)}")
