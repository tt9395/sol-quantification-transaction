import os
from dataclasses import dataclass, field
from typing import Optional

@dataclass
class DatabaseConfig:
    host: str = os.getenv("DB_HOST", "oracle")
    port: int = int(os.getenv("DB_PORT", "30432"))
    database: str = os.getenv("DB_NAME", "ops_core")
    user: str = os.getenv("DB_USER", "postgres")
    password: str = os.getenv("DB_PASSWORD", "postgres")

@dataclass
class WebsocketConfig:
    token_creation_uri: str = "wss://pumpportal.fun/api/data"
    trade_uri: str = "wss://pumpportal.fun/api/data"  # Assuming same endpoint
    reconnect_interval: int = 5  # seconds
    ping_interval: Optional[int] = 30  # seconds, None to disable

@dataclass
class SubscriptionConfig:
    # How often subscription manager checks for new tokens to subscribe
    manager_check_interval: int = 5  # 5 seconds
    # How long to keep subscribed to a token's trades after creation
    token_subscription_window: int = 900  # 15 minutes in seconds

@dataclass
class CallStaticConfig:
    uri: str = "wss://api.callstaticrpc.com/pumpfun/v1/streams"
    api_key: str = os.getenv("CALLSTATIC_API_KEY")

@dataclass
class RedisConfig:
    host: str = os.getenv("REDIS_HOST", "localhost")
    port: int = int(os.getenv("REDIS_PORT", "6379"))

@dataclass
class Config:
    db: DatabaseConfig = field(default_factory=DatabaseConfig)
    ws: WebsocketConfig = field(default_factory=WebsocketConfig)
    callstatic: CallStaticConfig = field(default_factory=CallStaticConfig)
    redis: RedisConfig = field(default_factory=RedisConfig)

# Global config instance with default values
config = Config()

# Usage example:
# from config import config
# db_host = config.db.host
# ws_uri = config.ws.token_creation_uri
