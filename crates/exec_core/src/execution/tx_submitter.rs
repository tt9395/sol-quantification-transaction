use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use solana_client::{rpc_client::RpcClient, rpc_config::RpcSendTransactionConfig};
use solana_sdk::{
    commitment_config::{CommitmentConfig, CommitmentLevel},
    signature::{Keypair, Signature},
    transaction::VersionedTransaction,
};
use tokio_retry2::{strategy::FixedInterval, Retry, RetryError};
use tracing::{info, instrument};

#[async_trait]
pub trait TransactionSubmitter: Send + Sync {
    fn signer_keypair(&self) -> &Keypair;
    async fn submit_transaction(
        &self,
        message: &solana_sdk::message::VersionedMessage,
        skip_simulation: bool,
    ) -> Result<Signature>;
    async fn confirm_transaction(&self, signature: Signature) -> Result<()>;
}

pub struct SolanaTransactionSubmitter {
    signer_keypair: Keypair,
    rpc_client: RpcClient,
}

impl SolanaTransactionSubmitter {
    pub fn new(signer_keypair: Keypair, rpc_url: String) -> Self {
        Self {
            signer_keypair,
            rpc_client: RpcClient::new(rpc_url),
        }
    }
}

#[async_trait]
impl TransactionSubmitter for SolanaTransactionSubmitter {
    #[instrument(skip(self), level = "info")]
    async fn submit_transaction(
        &self,
        message: &solana_sdk::message::VersionedMessage,
        skip_simulation: bool,
    ) -> Result<Signature> {
        let transaction = VersionedTransaction::try_new(message.clone(), &[&self.signer_keypair])
            .map_err(|e| anyhow!("Failed to sign transaction: {}", e))?;

        info!("sending transaction");

        if skip_simulation {
            let config = RpcSendTransactionConfig {
                skip_preflight: true,
                preflight_commitment: Some(CommitmentLevel::Confirmed),
                ..RpcSendTransactionConfig::default()
            };
            // Send the transaction without retries
            self.rpc_client
                .send_transaction_with_config(&transaction, config)
                .context("send transaction")
        } else {
            // Send the transaction without retries
            self.rpc_client
                .send_transaction(&transaction)
                .context("send transaction")
        }
    }

    #[instrument(skip(self), level = "info")]
    async fn confirm_transaction(&self, signature: Signature) -> Result<()> {
        let commitment_config = CommitmentConfig::confirmed();
        // Retry for up to 60 seconds
        // After 60 seconds, the transaction is considered lost.
        let retry_strategy = FixedInterval::from_millis(500).take(120);

        Retry::spawn_notify(
            retry_strategy,
            || async {
                match self
                    .rpc_client
                    .confirm_transaction_with_commitment(&signature, commitment_config)
                {
                    Ok(response) => {
                        if response.value {
                            Ok(())
                        } else {
                            Err(RetryError::transient(anyhow!(
                                "Transaction(sig={}) not yet confirmed",
                                signature.to_string(),
                            )))
                        }
                    }
                    Err(e) => Err(RetryError::transient(anyhow!(
                        "Error confirming transaction(sig={}): {}",
                        e,
                        signature.to_string(),
                    ))),
                }
            },
            |error: &anyhow::Error, duration: Duration| {
                tracing::debug!(
                    error = ?error,
                    retry_in = ?duration,
                    "Waiting for transaction confirmation"
                );
            },
        )
        .await
    }

    fn signer_keypair(&self) -> &Keypair {
        &self.signer_keypair
    }
}
