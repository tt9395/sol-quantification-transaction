import logging
import psycopg2
from psycopg2.extras import RealDictCursor
from typing import Optional, Dict, Any
from contextlib import contextmanager

from config import config

logger = logging.getLogger(__name__)

class DatabaseConnection:
    def __init__(self):
        self._conn = None

    def connect(self) -> None:
        """Establish database connection"""
        if self._conn is None:
            try:
                self._conn = psycopg2.connect(
                    host=config.db.host,
                    port=config.db.port,
                    database=config.db.database,
                    user=config.db.user,
                    password=config.db.password,
                )
                logger.info("Database connection established")
            except Exception as e:
                logger.error(f"Database connection failed: {str(e)}")
                raise

    def close(self) -> None:
        """Close database connection"""
        if self._conn:
            self._conn.close()
            self._conn = None
            logger.info("Database connection closed")

    @contextmanager
    def get_cursor(self):
        """Context manager for database cursors"""
        if not self._conn:
            self.connect()
        
        cursor = self._conn.cursor(cursor_factory=RealDictCursor)
        try:
            yield cursor
            self._conn.commit()
        except Exception as e:
            self._conn.rollback()
            raise
        finally:
            cursor.close()

class TokenDatabase:
    def __init__(self, db_conn: DatabaseConnection):
        self.db = db_conn

    def upsert_token_creation(self, event_data: Dict[str, Any]) -> None:
        """Insert or update token creation event"""
        query = """
            INSERT INTO token_creation_events (
                signature, mint, trader_public_key, tx_type,
                initial_buy, bonding_curve_key, v_tokens_in_bonding_curve,
                v_sol_in_bonding_curve, market_cap_sol,
                token_name, token_symbol, uri,
                created_at
            ) VALUES (
                %(signature)s, %(mint)s, %(traderPublicKey)s, %(txType)s,
                %(initialBuy)s, %(bondingCurveKey)s, %(vTokensInBondingCurve)s,
                %(vSolInBondingCurve)s, %(marketCapSol)s,
                %(name)s, %(symbol)s, %(uri)s,
                NOW()
            )
            ON CONFLICT (signature, mint) DO NOTHING
            """
        
        try:
            with self.db.get_cursor() as cur:
                cur.execute(query, event_data)
                logger.info(f"Token creation event saved for mint: {event_data['mint']}")
        except Exception as e:
            logger.error(f"Failed to save token creation event: {str(e)}")
            raise

    def get_tokens_to_subscribe(self) -> list[str]:
        """Get list of token mints that need trade subscription"""
        query = """
            SELECT mint FROM token_creation_events
            WHERE created_at >= NOW() - INTERVAL '%s seconds'
            """
        
        try:
            with self.db.get_cursor() as cur:
                cur.execute(query, (config.subscription.token_subscription_window,))
                return [row['mint'] for row in cur.fetchall()]
        except Exception as e:
            logger.error(f"Failed to get tokens to subscribe: {str(e)}")
            raise

    def save_trade_event(self, event_data: Dict[str, Any]) -> None:
        """Save trade event to the pumpfun_trade_events table"""
        query = """
        INSERT INTO pumpfun_trade_events (
            signature, mint, trader_public_key, tx_type,
            token_amount, new_token_balance, 
            bonding_curve_key, v_tokens_in_bonding_curve, 
            v_sol_in_bonding_curve, market_cap_sol,
            created_at
        ) VALUES (
            %(signature)s, %(mint)s, %(traderPublicKey)s, %(txType)s,
            %(tokenAmount)s, %(newTokenBalance)s,
            %(bondingCurveKey)s, %(vTokensInBondingCurve)s, 
            %(vSolInBondingCurve)s, %(marketCapSol)s,
            %(created_at)s
        )
        ON CONFLICT (signature) DO NOTHING
        """
        
        try:
            with self.db.get_cursor() as cur:
                cur.execute(query, event_data)
                logger.debug(f"Trade event saved for mint: {event_data['mint']}")
        except Exception as e:
            logger.error(f"Failed to save trade event: {str(e)}")
            raise
