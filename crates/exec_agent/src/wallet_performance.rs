#[derive(Debug, Clone)]
pub struct WalletPerformance {
    pub total_trades: u32,
    pub winning_trades: u32,
    pub max_single_loss_pct: f64, // Max loss percentage (will be <= 0.0)
    pub current_consecutive_losses: u32, // Current streak of losses
}

impl Default for WalletPerformance {
    fn default() -> Self {
        Self {
            total_trades: 0,
            winning_trades: 0,
            max_single_loss_pct: 0.0, // Initialize max loss to 0.0 (no loss yet)
            current_consecutive_losses: 0,
        }
    }
}

impl WalletPerformance {
    // Accept pnl_pct to track loss details
    pub fn record_trade(&mut self, pnl_pct: f64) {
        self.total_trades += 1;
        if pnl_pct >= 0.0 {
            // Winning trade (including break-even)
            self.winning_trades += 1;
            self.current_consecutive_losses = 0; // Reset consecutive losses on a win
        } else {
            // Losing trade
            self.current_consecutive_losses += 1;
            // Update max single loss if this loss is greater (more negative)
            if pnl_pct < self.max_single_loss_pct {
                self.max_single_loss_pct = pnl_pct;
            }
        }
    }

    pub fn win_rate(&self) -> f64 {
        if self.total_trades == 0 {
            0.0
        } else {
            (self.winning_trades as f64 / self.total_trades as f64) * 100.0
        }
    }
}
