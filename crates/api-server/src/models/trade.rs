use clickhouse::Row;
use serde::{Deserialize, Serialize};

#[derive(Debug, Row, Deserialize)]
pub struct TradeEventRow {
    #[serde(with = "clickhouse::serde::time::datetime")]
    pub ts: time::OffsetDateTime,
    #[serde(with = "clickhouse::serde::time::date")]
    pub day: time::Date,
    pub queue: String,
    #[serde(rename = "txType")]
    pub tx_type: String,
    pub signature: String,
    pub mint: String,
    #[serde(rename = "traderPublicKey")]
    pub trader_public_key: String,
    #[serde(rename = "tokenAmount")]
    pub token_amount: f64,
    #[serde(rename = "newTokenBalance")]
    pub new_token_balance: Option<f64>,
    #[serde(rename = "bondingCurveKey")]
    pub bonding_curve_key: Option<String>,
    #[serde(rename = "vTokensInBondingCurve")]
    pub v_tokens_in_bonding_curve: f64,
    #[serde(rename = "vSolInBondingCurve")]
    pub v_sol_in_bonding_curve: f64,
    pub price: f64,
    #[serde(rename = "marketCapSol")]
    pub market_cap_sol: f64,
    #[serde(rename = "realSolReserves")]
    pub real_sol_reserves: f64,
    #[serde(rename = "realTokenReserves")]
    pub real_token_reserves: f64,
    #[serde(rename = "feeRecipient")]
    pub fee_recipient: String,
    #[serde(rename = "feeBasisPoints")]
    pub fee_basis_points: u16,
    #[serde(rename = "feeAmount")]
    pub fee_amount: f64,
    pub creator: String,
    #[serde(rename = "creatorFeeBasisPoints")]
    pub creator_fee_basis_points: u16,
    #[serde(rename = "creatorFeeAmount")]
    pub creator_fee_amount: f64,
    pub timestamp: u64,
    pub slot: u64,
    pub raw_json: String,
}

#[derive(Debug, Serialize)]
pub struct TradeEvent {
    pub mint: String,
    pub symbol: String,
    pub price: String,
    pub volume: String,
    pub timestamp: String,
    pub side: String,
    pub trade_id: String,
}

impl From<TradeEventRow> for TradeEvent {
    fn from(row: TradeEventRow) -> Self {
        let side = match row.tx_type.to_lowercase().as_str() {
            "buy" => "buy",
            "sell" => "sell",
            _ => "unknown",
        };

        Self {
            mint: row.mint.clone(),
            symbol: "PUMP".to_string(), // TODO: Fetch actual symbol from metadata
            price: format!("{:.10}", row.price),
            volume: format!("{:.10}", row.token_amount),
            timestamp: row
                .ts
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap(),
            side: side.to_string(),
            trade_id: row.signature,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct TradeQueryParams {
    pub start_time: String,
    pub end_time: String,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
}
