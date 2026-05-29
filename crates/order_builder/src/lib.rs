#![feature(let_chains)]
#![feature(slice_as_array)]
#![feature(result_flattening)]
#![feature(addr_parse_ascii)]

use prometheus::{
    CounterVec,
    core::{AtomicF64, GenericCounter, GenericGauge},
    opts, register_counter, register_counter_vec, register_gauge,
};
use serde::Deserialize;
use solana_client::rpc_client::RpcClient;
use solana_program::pubkey::Pubkey;
use solana_sdk::{
    account::Account, message::v0::MessageAddressTableLookup, transaction::VersionedTransaction,
};
use solana_transaction_status::{EncodedConfirmedBlock, EncodedTransactionWithStatusMeta};

//pub mod notifier;
//pub mod pumpfun;
pub mod pumpfun2;
pub mod ray_ammv4;
pub mod raydium_common;
pub mod raydium_library;
pub mod sol_px;
pub mod builder_stub;
//pub mod unirok;

pub const WSOL_ID: Pubkey = solana_sdk::pubkey!("So11111111111111111111111111111111111111112");

#[derive(Deserialize)]
pub struct BlockNotificationBlockValue {
    //slot: u64,
    pub block: EncodedConfirmedBlock,
}

#[derive(Deserialize)]
pub struct BlockNotificationBlockContext {
    pub slot: u64,
}

#[derive(Deserialize)]
pub struct BlockNotificationBlockResult {
    pub context: BlockNotificationBlockContext,
    pub value: BlockNotificationBlockValue,
}

#[derive(Deserialize)]
pub struct BlockNotificationBlockParams {
    pub result: BlockNotificationBlockResult,
}

#[derive(Deserialize)]
pub struct BlockNotifResponse {
    //jsonrpc: String,
    //method: String,
    pub params: BlockNotificationBlockParams,
}

#[derive(Default)]
pub struct Metrics {
    pub blocks_total: Option<GenericCounter<AtomicF64>>,
    pub txns_total: Option<GenericCounter<AtomicF64>>,
    pub txn_err_count_total: Option<GenericCounter<AtomicF64>>,
    pub txns_by_market_total: Option<CounterVec>,
    pub rx_delay: Option<GenericGauge<AtomicF64>>,
    pub raw_bytes_total: Option<GenericCounter<AtomicF64>>,
    pub native_transfers_total: Option<GenericCounter<AtomicF64>>,
    pub native_transfers_volume: Option<GenericCounter<AtomicF64>>,
    pub block_processing_time: Option<GenericGauge<AtomicF64>>,
    pub addr_lookup_time: Option<GenericGauge<AtomicF64>>,
    pub sol_price: Option<GenericGauge<AtomicF64>>,
    pub trades_total: Option<GenericCounter<AtomicF64>>,
}

#[derive(Debug)]
pub struct TokenXfer {
    pub from: Pubkey,
    pub to: Pubkey,
    pub amount: u64,
}

#[derive(Debug)]
pub struct TxnDecodeCtx<'a> {
    pub bctx: &'a BlockDecodeCtx<'a>,
    pub static_keys: &'a [Pubkey],
    pub addr_lookups: &'a Option<&'a [MessageAddressTableLookup]>,
    pub txn_lut_cache: &'a mut Option<(Vec<(u8, Pubkey)>, Account)>,
}

pub struct BlockDecodeCtx<'a> {
    pub conn: &'a RpcClient,
    pub ver_txn: &'a VersionedTransaction,
    pub metrics: &'a Metrics,
    pub raw_txn: &'a EncodedTransactionWithStatusMeta,
    pub observe_list: &'a std::collections::HashSet<Pubkey>,
    pub cur_slot: u64,
    pub rx_time: f64,
    pub block_time: f64,
    pub tx_idx: usize,
}

impl std::fmt::Debug for BlockDecodeCtx<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockDecodeCtx")
            .field("ver_txn", &self.ver_txn)
            .field("raw_txn", &self.raw_txn)
            .field("observe_list", &self.observe_list)
            .field("cur_slot", &self.cur_slot)
            .field("rx_time", &self.rx_time)
            .field("block_time", &self.block_time)
            .field("tx_idx", &self.tx_idx)
            .finish()
    }
}

pub fn time_it<F: FnOnce() -> R, R, MF: FnOnce(std::time::Duration)>(
    name: Option<&str>,
    f: F,
    meta_fn: Option<MF>,
) -> R {
    let start = std::time::Instant::now();
    let r = f();
    let elapsed = start.elapsed();

    if let Some(name) = name {
        eprintln!("{}: {:?}", name, elapsed);
    }

    if let Some(meta_fn) = meta_fn {
        meta_fn(elapsed);
    }

    r
}

pub fn init_metrics() -> Metrics {
    let mut metrics = Metrics::default();

    {
        metrics.blocks_total =
            Some(register_counter!("blocks_total", "blocks total count").unwrap());

        metrics.rx_delay = Some(register_gauge!("rx_delay", "rx delay").unwrap());
        metrics.raw_bytes_total =
            Some(register_counter!("raw_bytes_total", "raw bytes total").unwrap());
        metrics.native_transfers_total =
            Some(register_counter!("native_transfers_total", "native transfers total").unwrap());
        metrics.native_transfers_volume =
            Some(register_counter!("native_transfers_volume", "native transfers volume").unwrap());

        metrics.txns_total = Some(register_counter!("txns_total", "txns total count").unwrap());

        metrics.txn_err_count_total =
            Some(register_counter!("txn_err_count_total", "txn error count total").unwrap());

        let tx_by_mkt_opts = opts!("txns_by_market_total", "txns by market total");
        metrics.txns_by_market_total =
            Some(register_counter_vec!(tx_by_mkt_opts, &["market"]).unwrap());

        metrics.block_processing_time =
            Some(register_gauge!("block_processing_time", "block processing time").unwrap());

        metrics.addr_lookup_time =
            Some(register_gauge!("addr_lookup_time", "address lookup time").unwrap());

        metrics.sol_price = Some(register_gauge!("sol_price", "sol price").unwrap());

        metrics.trades_total =
            Some(register_counter!("trades_total", "trades total count").unwrap());
    }

    metrics
}
