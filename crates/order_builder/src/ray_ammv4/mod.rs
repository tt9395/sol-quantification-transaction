#![allow(warnings)]

use crate::ray_ammv4;
use solana_program::pubkey::Pubkey;

pub mod error;
pub mod instruction;
pub mod invokers;
pub mod log;
pub mod math;
pub mod processor;
pub mod state;

pub struct MarketsInfo {
    markets: std::collections::HashMap<Pubkey, ray_ammv4::state::AmmInfo>,
}

impl MarketsInfo {
    pub fn lookup(&self, market: &Pubkey) -> Option<&ray_ammv4::state::AmmInfo> {
        self.markets.get(market)
    }

    pub fn insert(&mut self, market: Pubkey, info: ray_ammv4::state::AmmInfo) {
        self.markets.insert(market, info);
    }

    pub fn lookup_or_insert_with<F: FnOnce() -> ray_ammv4::state::AmmInfo>(
        &mut self,
        market: &Pubkey,
        f: F,
    ) -> &ray_ammv4::state::AmmInfo {
        self.markets.entry(*market).or_insert_with(f)
    }

    pub fn lookup_or_insert_if<F: FnOnce() -> Option<ray_ammv4::state::AmmInfo>>(
        &mut self,
        market: &Pubkey,
        f: F,
    ) -> Option<&ray_ammv4::state::AmmInfo> {
        let entry = self.markets.entry(*market);

        return if let std::collections::hash_map::Entry::Vacant(_) = entry {
            //eprintln!("lookup_or_insert_if: market={}", market);
            if let Some(info) = f() {
                entry.insert_entry(info);
                Some(self.markets.get(market).unwrap())
            } else {
                None
            }
        } else {
            Some(self.markets.get(market).unwrap())
        };
    }
}

static MARKET_INFO_CACHE: once_cell::sync::Lazy<std::sync::RwLock<MarketsInfo>> =
    once_cell::sync::Lazy::new(|| {
        std::sync::RwLock::new(MarketsInfo {
            markets: std::collections::HashMap::new(),
        })
    });
