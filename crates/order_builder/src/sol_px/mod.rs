#[derive(Default)]
pub struct SolPriceFeed {
    pub price: std::sync::atomic::AtomicU64,
    pub decimals: std::sync::atomic::AtomicU8,
}

impl SolPriceFeed {
    pub fn update_price(&self, new_price: u64) {
        self.price
            .store(new_price, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn update_decimals(&self, new_decimals: u8) {
        self.decimals
            .store(new_decimals, std::sync::atomic::Ordering::Relaxed);
    }
}

pub static SOL_PRICE_FEED: once_cell::sync::Lazy<SolPriceFeed> =
    once_cell::sync::Lazy::new(|| SolPriceFeed::default());
