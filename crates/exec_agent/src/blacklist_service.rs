use std::{
    collections::HashSet,
    sync::{Arc, RwLock},
};

use anyhow::{Context, Result};
use async_trait::async_trait;
use redis::{Client, aio::ConnectionManager};
use tracing::{error, info};

/// Trait for managing blacklisted wallet addresses.
#[async_trait]
pub trait BlacklistService: Send + Sync {
    /// Adds a wallet address to the blacklist.
    /// Returns true if the wallet was newly added, false if it was already blacklisted.
    async fn add_to_blacklist(&self, wallet_address: String) -> Result<bool>;

    /// Checks if a wallet address is currently blacklisted.
    async fn is_blacklisted(&self, wallet_address: &str) -> Result<bool>;
}

/// In-memory implementation of BlacklistService that manages a list of blacklisted wallet addresses.
#[derive(Clone, Debug)]
pub struct InMemoryBlacklistService {
    blacklisted_wallets: Arc<RwLock<HashSet<String>>>,
}

impl InMemoryBlacklistService {
    /// Creates a new, empty in-memory blacklist service.
    pub fn new() -> Self {
        info!("Creating new InMemoryBlacklistService");
        Self {
            blacklisted_wallets: Arc::new(RwLock::new(HashSet::new())),
        }
    }
}

#[async_trait]
impl BlacklistService for InMemoryBlacklistService {
    /// Adds a wallet address to the blacklist.
    /// Returns true if the wallet was newly added, false if it was already blacklisted.
    async fn add_to_blacklist(&self, wallet_address: String) -> Result<bool> {
        match self.blacklisted_wallets.write() {
            Ok(mut writer) => {
                if writer.insert(wallet_address.clone()) {
                    info!(
                        wallet_address = wallet_address,
                        "Added wallet to blacklist."
                    );
                    Ok(true)
                } else {
                    // Already existed, no change needed
                    info!(
                        wallet_address = wallet_address,
                        "Wallet already in blacklist."
                    );
                    Ok(false)
                }
            }
            Err(e) => {
                error!(
                    "Failed to acquire write lock for blacklist, cannot add wallet {}: {}",
                    wallet_address, e
                );
                Ok(false)
            }
        }
    }

    /// Checks if a wallet address is currently blacklisted.
    async fn is_blacklisted(&self, wallet_address: &str) -> Result<bool> {
        match self.blacklisted_wallets.try_read() {
            Ok(reader) => Ok(reader.contains(wallet_address)),
            Err(e) => {
                error!(
                    "Failed to acquire read lock for blacklist check on wallet {}: {}. Assuming not blacklisted.",
                    wallet_address, e
                );
                // Default to false if lock cannot be acquired to avoid blocking unnecessarily
                Ok(false)
            }
        }
    }
}

impl Default for InMemoryBlacklistService {
    fn default() -> Self {
        Self::new()
    }
}

/// Redis implementation of AsyncBlacklistService that manages blacklisted wallet addresses in Redis.
#[derive(Clone)]
pub struct RedisBlacklistService {
    /// Redis connection manager
    conn_manager: ConnectionManager,
    /// Redis key prefix for blacklisted addresses
    key_prefix: String,
    /// TTL for blacklisted addresses in seconds
    ttl_seconds: u64,
}

impl RedisBlacklistService {
    /// Creates a new RedisBlacklistService instance
    pub async fn new(redis_url: &str, key_prefix: String, ttl_seconds: u64) -> Result<Self> {
        let redis_client = Client::open(redis_url)
            .context("Failed to create Redis client for blacklist service")?;

        let conn_manager = ConnectionManager::new(redis_client)
            .await
            .context("Failed to create Redis connection manager for blacklist service")?;

        info!(
            redis_url = redis_url,
            key_prefix = key_prefix,
            ttl_seconds = ttl_seconds,
            "Creating new RedisBlacklistService"
        );

        Ok(Self {
            conn_manager,
            key_prefix,
            ttl_seconds,
        })
    }

    /// Generates the Redis key for a given wallet address
    fn get_key(&self, wallet_address: &str) -> String {
        format!("{}/blacklist/{}", self.key_prefix, wallet_address)
    }
}

#[async_trait]
impl BlacklistService for RedisBlacklistService {
    /// Adds a wallet address to the blacklist with TTL.
    /// Returns true if the wallet was newly added, false if it was already blacklisted.
    async fn add_to_blacklist(&self, wallet_address: String) -> Result<bool> {
        let key = self.get_key(&wallet_address);
        let mut conn = self.conn_manager.clone();

        // Check if the key already exists before setting it
        let exists: bool = redis::cmd("EXISTS")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .context("Failed to check if wallet address exists in blacklist")?;

        if exists {
            info!(
                wallet_address = wallet_address,
                "Wallet already in Redis blacklist"
            );
            return Ok(false);
        }

        // Set the key with TTL - the value "1" doesn't matter, only the existence of the key
        let _: () = redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("EX")
            .arg(self.ttl_seconds)
            .query_async(&mut conn)
            .await
            .context("Failed to add wallet address to Redis blacklist")?;

        info!(
            wallet_address = wallet_address,
            ttl_seconds = self.ttl_seconds,
            "Added wallet to Redis blacklist"
        );

        Ok(true)
    }

    /// Checks if a wallet address is currently blacklisted.
    async fn is_blacklisted(&self, wallet_address: &str) -> Result<bool> {
        let key = self.get_key(wallet_address);
        let mut conn = self.conn_manager.clone();

        let exists: bool = redis::cmd("EXISTS")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .context("Failed to check if wallet address is blacklisted")?;

        Ok(exists)
    }
}
