use std::{any::Any, str::FromStr};

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::Serialize;
use solana_sdk::pubkey::Pubkey;
use trade_server::{
    notifier,
    notifier::Notifiable,
    signal::{SignalMetadata, TradableSignal},
};
use trading_types::TokenTradeEvent;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SniperSignal {
    pub signal_meta: SignalMetadata,
    pub detection_time: DateTime<Utc>,
    pub wallet_address: String,
    pub mint: String,
    pub price: f64,
    pub trade_event: TokenTradeEvent,
    pub pass_filter: bool,
    pub slot: u64,
    pub sol_amount: f64,         // Add this field to track SOL amount
    pub creator: Option<Pubkey>, // Add creator field
}

impl SniperSignal {
    pub fn new(
        detection_time: DateTime<Utc>,
        wallet_address: String,
        mint: String,
        price: f64,
        trade_event: TokenTradeEvent,
        slot: u64,
    ) -> Self {
        // Calculate SOL amount from token amount and price
        let token_amount = trade_event.pumpfun().map_or(0.0, |pf| pf.token_amount);
        // If the result is in lamports, convert to SOL by dividing by 1e9
        let sol_amount = (token_amount * price) / 1_000_000_000.0;

        // Extract creator from PumpFun trade event if available
        let creator = trade_event.pumpfun().and_then(|pf| {
            pf.creator
                .as_ref()
                .and_then(|creator_str| match Pubkey::from_str(creator_str) {
                    Ok(pubkey) => Some(pubkey),
                    Err(_) => {
                        tracing::warn!("Failed to parse creator pubkey: {}", creator_str);
                        None
                    }
                })
        });

        Self {
            signal_meta: SignalMetadata::new(),
            detection_time,
            wallet_address,
            mint,
            price,
            trade_event,
            pass_filter: true, // Default pass_filter to true, can be changed later
            slot,
            sol_amount,
            creator,
        }
    }
}

impl TradableSignal for SniperSignal {
    fn signal_id(&self) -> &str {
        self.signal_meta.id()
    }

    fn signal_type(&self) -> &str {
        "sniper"
    }

    fn as_notifiable(&self) -> Option<Box<dyn Notifiable + Send + Sync>> {
        Some(Box::new(self.clone()))
    }

    fn get_mint(&self) -> Option<&str> {
        Some(&self.mint)
    }

    fn get_price(&self) -> Option<f64> {
        Some(self.price)
    }

    fn get_timestamp(&self) -> Option<DateTime<Utc>> {
        Some(self.detection_time)
    }

    fn get_slot(&self) -> Option<u64> {
        Some(self.slot)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_creator(&self) -> Option<solana_sdk::pubkey::Pubkey> {
        self.creator
    }
}

impl Notifiable for SniperSignal {
    fn notification_type(&self) -> &str {
        notifier::SIGNAL_NOTIFICATION
    }

    fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    fn to_html(&self) -> Result<String> {
        Ok(format!(
            "<b>🔫 Sniper Alert!</b>\n\n\
            <b>Token Mint:</b> {}\n\
            <b>Detection Time:</b> {}\n\
            <b>Smart Money Wallet:</b> {}\n\
            <b>Price:</b> ${:.8}\n\
            <b>Trade Amount:</b> {:.2} tokens\n\
            <b>SOL Amount:</b> {:.2} SOL\n\
            <b>Creator:</b> {}\n",
            self.mint,
            self.detection_time.format("%Y-%m-%d %H:%M:%S UTC"),
            self.wallet_address,
            self.price,
            self.trade_event.pumpfun().unwrap().token_amount,
            self.sol_amount,
            self.creator
                .map_or("Unknown".to_string(), |pk| pk.to_string())
        ))
    }
}
