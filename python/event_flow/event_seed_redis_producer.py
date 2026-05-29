import json
import logging
from typing import Dict, Any, Optional
import redis
from datetime import datetime

from sub_base import BaseSubscriber
from ws_manager import WebSocketManager

logger = logging.getLogger(__name__)

class TokenCreationValidationError(Exception):
    """Custom exception for token creation data validation failures"""
    pass

class TokenCreationRedisProducer(BaseSubscriber):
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
            decode_responses=True
        )
        self.queue_name = queue_name
        self.queue_max_length = queue_max_length
        
        # Required fields for token creation events
        self.required_fields = {
            'signature',
            'mint',
            'traderPublicKey',
            'txType',
            'initialBuy',
            'bondingCurveKey',
            'name',
            'symbol',
            'uri'
        }

    def _validate_token_creation_data(self, data: Dict[str, Any]) -> None:
        """
        Validate the token creation data structure and content.
        Raises TokenCreationValidationError if validation fails.
        """
        if not isinstance(data, dict):
            raise TokenCreationValidationError(f"Data must be a dictionary, got {type(data)}")
            
        # Check required fields
        missing_required = [field for field in self.required_fields 
                          if field not in data or data[field] is None]
        if missing_required:
            raise TokenCreationValidationError(f"Missing required fields: {missing_required}")
            
        # Validate specific field types
        if not isinstance(data['initialBuy'], (int, float)):
            raise TokenCreationValidationError(
                f"initialBuy must be numeric, got {type(data['initialBuy'])}"
            )
            
        if data['txType'] != 'create':
            raise TokenCreationValidationError(f"Invalid txType: {data['txType']}")
            
        # Validate string fields
        string_fields = {'signature', 'mint', 'traderPublicKey', 'bondingCurveKey', 
                        'name', 'symbol', 'uri'}
        for field in string_fields:
            if not isinstance(data.get(field), str):
                raise TokenCreationValidationError(
                    f"{field} must be a string, got {type(data.get(field))}"
                )
                
        # Validate numeric fields
        numeric_fields = {'vTokensInBondingCurve', 'vSolInBondingCurve', 'marketCapSol'}
        for field in numeric_fields:
            if field in data and not isinstance(data[field], (int, float, type(None))):
                raise TokenCreationValidationError(
                    f"{field} must be numeric or None, got {type(data[field])}"
                )

    def _normalize_data(self, data: Dict[str, Any]) -> Dict[str, Any]:
            """
            Normalize and clean the token creation data.
            Returns normalized data dictionary.
            Missing fields are kept as None rather than being set to defaults.
            Timestamp is in Unix milliseconds.
            """
            normalized = {
                'signature': data['signature'],
                'mint': data['mint'],
                'traderPublicKey': data['traderPublicKey'],
                'txType': data['txType'],
                'initialBuy': float(data['initialBuy']),
                'bondingCurveKey': data['bondingCurveKey'],
                'vTokensInBondingCurve': float(data['vTokensInBondingCurve']) if 'vTokensInBondingCurve' in data else None,
                'vSolInBondingCurve': float(data['vSolInBondingCurve']) if 'vSolInBondingCurve' in data else None,
                'marketCapSol': float(data['marketCapSol']) if 'marketCapSol' in data else None,
                'name': data['name'],
                'symbol': data['symbol'],
                'uri': data['uri'],
                'timestamp': int(datetime.utcnow().timestamp() * 1000)  # Convert to Unix milliseconds
            }
            return normalized

    async def _handle_message(self, message: str) -> None:
        """Handle incoming WebSocket messages"""
        try:
            # Parse the message
            logger.debug(f"Received raw message: {message}")
            event_data = json.loads(message)
            
            try:
                # Validate the data
                self._validate_token_creation_data(event_data)
                # Normalize the data
                normalized_data = self._normalize_data(event_data)
            except TokenCreationValidationError as e:
                logger.warning(f"Skipping invalid token creation data: {str(e)}")
                return
                
            # Serialize to JSON
            json_str = json.dumps(normalized_data)
            
            # Push to Redis list with LPUSH and trim to max length
            pipe = self.redis_client.pipeline()
            pipe.lpush(self.queue_name, json_str)
            pipe.ltrim(self.queue_name, 0, self.queue_max_length - 1)
            pipe.execute()
            
            logger.info(f"Successfully pushed token creation event to Redis queue: {self.queue_name}")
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
            logger.info("Redis token creation producer connected and Redis connection verified")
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
