use std::{collections::HashSet, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use prometheus::Registry;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::{sync::RwLock, task::JoinHandle, time::sleep};
use tracing::{error, info, warn};

use crate::{config::WalletServiceConfig, metrics::WalletServiceMetrics};

// --- Structs for JSON Deserialization ---

#[derive(Deserialize, Debug)]
struct WalletData {
    traderpublickey: String,
}

#[derive(Deserialize, Debug)]
struct WalletResponseResult {
    data: Vec<WalletData>,
}

#[derive(Deserialize, Debug)]
struct WalletResponse {
    result: Option<WalletResponseResult>,
    error: Option<serde_json::Value>,
}

// --- JSON-RPC Request Structure ---
#[derive(Serialize)]
struct JsonRpcRequest {
    jsonrpc: &'static str,
    method: String,
    params: JsonRpcParams,
    id: u64,
}

#[derive(Serialize)]
struct JsonRpcParams {
    limit: Option<usize>,
    ttl: Option<u64>,
    slots: Option<u64>,
    prediction_threshold: Option<f64>,
}

// --- Client Logic ---

#[derive(Clone)]
pub struct WalletService {
    config: Option<WalletServiceConfig>,
    http_client: Client,
    config_watched_wallets: HashSet<String>,
    service_watched_wallets: Arc<RwLock<HashSet<String>>>,
    metrics: Option<WalletServiceMetrics>,
}

impl WalletService {
    pub fn new(
        config: Option<WalletServiceConfig>,
        config_wallets: HashSet<String>,
        registry: &Registry,
    ) -> Result<Self> {
        info!(
            num_config_wallets = config_wallets.len(),
            service_enabled = config.as_ref().map_or(false, |c| c.enabled),
            "Creating WalletService"
        );

        let metrics = match WalletServiceMetrics::new(registry) {
            Ok(m) => Some(m),
            Err(e) => {
                error!("Failed to create wallet service metrics: {:?}", e);
                None
            }
        };

        if let Some(metrics) = &metrics {
            metrics
                .watched_wallets_count
                .set(config_wallets.len() as f64);
        }

        Ok(Self {
            config,
            http_client: Client::new(),
            config_watched_wallets: config_wallets,
            service_watched_wallets: Arc::new(RwLock::new(HashSet::new())),
            metrics,
        })
    }

    async fn fetch_wallets_from_service(&self) -> Result<HashSet<String>> {
        let service_config = self
            .config
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Wallet service is not configured"))?;
        if !service_config.enabled {
            return Ok(HashSet::new());
        }

        let method = service_config
            .method
            .as_deref()
            .unwrap_or("get_wallet_search_results");

        let request_body = JsonRpcRequest {
            jsonrpc: "2.0",
            method: method.to_string(),
            params: JsonRpcParams {
                limit: service_config.request_limit,
                ttl: service_config.ttl,
                slots: service_config.slots,
                prediction_threshold: service_config.prediction_threshold,
            },
            id: 1,
        };

        let response = self
            .http_client
            .post(&service_config.url)
            .json(&request_body)
            .send()
            .await
            .context("Failed to send request to wallet service")?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response
                .text()
                .await
                .unwrap_or_else(|_| "Failed to read response body".to_string());
            return Err(anyhow::anyhow!(
                "Wallet service request failed with status {}: {}",
                status,
                text
            ));
        }

        let response_data: WalletResponse = response
            .json()
            .await
            .context("Failed to parse JSON response from wallet service")?;

        if let Some(err) = response_data.error {
            return Err(anyhow::anyhow!(
                "Wallet service returned JSON-RPC error: {}",
                err
            ));
        }

        match response_data.result {
            Some(result) => {
                let wallets = result
                    .data
                    .into_iter()
                    .map(|d| d.traderpublickey)
                    .collect::<HashSet<String>>();
                tracing::debug!(num_wallets = wallets.len(), "Fetched wallets from service");
                Ok(wallets)
            }
            None => {
                warn!("Wallet service response did not contain a 'result' field");
                Ok(HashSet::new())
            }
        }
    }

    pub fn start_background_updater(self: Arc<Self>) -> Option<JoinHandle<()>> {
        let service_config = match &self.config {
            Some(c) if c.enabled => c,
            _ => {
                info!(
                    "Wallet service fetching is disabled or not configured. Background task not started."
                );
                return None;
            }
        };

        let interval = Duration::from_secs(service_config.fetch_interval_seconds);
        info!(?interval, "Starting periodic wallet fetching task");

        let updater_self = Arc::clone(&self);
        let handle = tokio::spawn(async move {
            loop {
                match updater_self.fetch_wallets_from_service().await {
                    Ok(fetched_wallets) => {
                        let num_fetched = fetched_wallets.len();
                        {
                            let mut wallets_lock =
                                updater_self.service_watched_wallets.write().await;
                            *wallets_lock = fetched_wallets;
                        }
                        if let Some(metrics) = &updater_self.metrics {
                            let total_watched =
                                updater_self.config_watched_wallets.len() + num_fetched;
                            metrics.watched_wallets_count.set(total_watched as f64);
                            tracing::debug!(
                                num_fetched,
                                num_config = updater_self.config_watched_wallets.len(),
                                total_watched,
                                "Successfully updated watched wallets."
                            );
                        } else {
                            tracing::debug!(
                                num_fetched,
                                num_config = updater_self.config_watched_wallets.len(),
                                "Successfully updated watched wallets (metrics disabled)."
                            );
                        }
                    }
                    Err(e) => {
                        error!("Failed to fetch wallets from service: {:?}", e);
                    }
                }
                sleep(interval).await;
            }
        });
        Some(handle)
    }

    pub fn is_wallet_watched(&self, wallet_address: &str) -> bool {
        if self.config_watched_wallets.contains(wallet_address) {
            return true;
        }

        match self.service_watched_wallets.try_read() {
            Ok(service_wallets) => service_wallets.contains(wallet_address),
            Err(_) => {
                warn!(wallet = %wallet_address, "Could not acquire read lock on service wallets, assuming not watched.");
                false
            }
        }
    }
}
