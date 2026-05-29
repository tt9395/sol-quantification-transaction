use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Dex {
    PumpFun,
    RayAMMv4,
    MetDLMM,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TradeEventType {
    Create,
    Buy,
    Sell,
    Swap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseTradeEvent {
    pub dex: Dex,
    pub signature: String,
    pub trader_public_key: String,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    pub timestamp: DateTime<Utc>,
    pub slot: u64,
    pub tx_type: TradeEventType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PumpFunTradeEvent {
    pub base: BaseTradeEvent,
    pub mint: String,
    pub token_amount: f64,
    pub sol_amount: Option<f64>,
    pub new_token_balance: Option<f64>,
    pub bonding_curve_key: Option<String>,
    pub v_tokens_in_bonding_curve: Option<f64>,
    pub v_sol_in_bonding_curve: Option<f64>,
    pub market_cap_sol: Option<f64>,
    pub real_sol_reserves: Option<f64>,
    pub real_token_reserves: Option<f64>,
    pub fee_recipient: Option<String>,
    pub fee_basis_points: Option<u16>,
    pub fee_amount: Option<f64>,
    pub creator: Option<String>,
    pub creator_fee_basis_points: Option<u16>,
    pub creator_fee_amount: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RayAMMv4TradeSwapDirection {
    BaseIn,
    BaseOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RayAMMv4TradeEvent {
    pub base: BaseTradeEvent,
    pub direction: RayAMMv4TradeSwapDirection,
    pub market: String,
    pub input_token_mint: String,
    pub output_token_mint: String,
    pub qty_in: u64,
    pub qty_out: u64,
}

#[derive(PartialEq, Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MetDLMMSwapDirection {
    BaseIn,
    BaseOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetDLMMTradeEvent {
    pub base: BaseTradeEvent,
    pub direction: MetDLMMSwapDirection,
    pub market: String,
    pub input_token_mint: String,
    pub output_token_mint: String,
    pub qty_in: u64,
    pub qty_out: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum TokenTradeEvent {
    PumpFun(PumpFunTradeEvent),
    RayAMMv4(RayAMMv4TradeEvent),
    MetDLMM(MetDLMMTradeEvent),
}

impl RayAMMv4TradeEvent {
    pub fn new(
        signature: String,
        trader_public_key: String,
        tx_type: TradeEventType,
        direction: RayAMMv4TradeSwapDirection,
        market: String,
        input_token_mint: String,
        output_token_mint: String,
        qty_in: u64,
        qty_out: u64,
        timestamp: DateTime<Utc>,
        slot: u64,
    ) -> Self {
        Self {
            base: BaseTradeEvent {
                dex: Dex::RayAMMv4,
                signature,
                trader_public_key,
                timestamp,
                slot,
                tx_type,
            },
            direction,
            market,
            input_token_mint,
            output_token_mint,
            qty_in,
            qty_out,
        }
    }
}

impl PumpFunTradeEvent {
    pub fn new(
        signature: String,
        mint: String,
        trader_public_key: String,
        tx_type: TradeEventType,
        token_amount: f64,
        sol_amount: Option<f64>,
        v_tokens_in_bonding_curve: Option<f64>,
        v_sol_in_bonding_curve: Option<f64>,
        market_cap_sol: Option<f64>,
        // New parameters
        real_sol_reserves: Option<f64>,
        real_token_reserves: Option<f64>,
        fee_recipient: Option<String>,
        fee_basis_points: Option<u16>,
        fee_amount: Option<f64>,
        creator: Option<String>,
        creator_fee_basis_points: Option<u16>,
        creator_fee_amount: Option<f64>,
        timestamp: DateTime<Utc>,
        slot: u64,
    ) -> Self {
        Self {
            base: BaseTradeEvent {
                dex: Dex::PumpFun,
                signature,
                trader_public_key,
                timestamp,
                slot,
                tx_type,
            },
            mint,
            token_amount,
            sol_amount,
            new_token_balance: None,
            bonding_curve_key: None,
            v_tokens_in_bonding_curve,
            v_sol_in_bonding_curve,
            market_cap_sol,
            // New fields
            real_sol_reserves,
            real_token_reserves,
            fee_recipient,
            fee_basis_points,
            fee_amount,
            creator,
            creator_fee_basis_points,
            creator_fee_amount,
        }
    }
}

impl From<PumpFunTradeEvent> for TokenTradeEvent {
    fn from(event: PumpFunTradeEvent) -> Self {
        TokenTradeEvent::PumpFun(event)
    }
}

impl TryFrom<TokenTradeEvent> for PumpFunTradeEvent {
    type Error = anyhow::Error;

    fn try_from(value: TokenTradeEvent) -> Result<Self, Self::Error> {
        match value {
            TokenTradeEvent::PumpFun(event) => Ok(event),
            TokenTradeEvent::RayAMMv4(_) => Err(anyhow::anyhow!(
                "Cannot extract PumpFun event from RayAMMv4 TokenTradeEvent"
            )),
            TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => Err(anyhow::anyhow!(
                "Cannot extract PumpFun event from MetDLMMTradeEvent: {:?}",
                met_dlmmtrade_event
            )),
        }
    }
}

impl From<RayAMMv4TradeEvent> for TokenTradeEvent {
    fn from(event: RayAMMv4TradeEvent) -> Self {
        TokenTradeEvent::RayAMMv4(event)
    }
}

impl TryFrom<TokenTradeEvent> for RayAMMv4TradeEvent {
    type Error = anyhow::Error;

    fn try_from(value: TokenTradeEvent) -> Result<Self, Self::Error> {
        match value {
            TokenTradeEvent::RayAMMv4(event) => Ok(event),
            TokenTradeEvent::PumpFun(_) => Err(anyhow::anyhow!(
                "Cannot extract RayAMMv4 event from TokenTradeEvent"
            )),
            TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => Err(anyhow::anyhow!(
                "Cannot extract RayAMMv4 event from MetDLMMTradeEvent: {:?}",
                met_dlmmtrade_event
            )),
        }
    }
}

impl MetDLMMTradeEvent {
    pub fn new(
        signature: String,
        user: String,
        slot: u64,
        tx_type: TradeEventType,
        direction: MetDLMMSwapDirection,
        market: String,
        input_token_mint: String,
        output_token_mint: String,
        qty_in: u64,
        qty_out: u64,
        timestamp: DateTime<Utc>,
    ) -> Self {
        Self {
            base: BaseTradeEvent {
                dex: Dex::MetDLMM,
                signature,
                trader_public_key: user,
                slot,
                timestamp,
                tx_type,
            },
            direction,
            market,
            input_token_mint,
            output_token_mint,
            qty_in,
            qty_out,
        }
    }
    pub fn is_base_in(&self) -> bool {
        self.direction == MetDLMMSwapDirection::BaseIn
    }
    pub fn is_base_out(&self) -> bool {
        self.direction == MetDLMMSwapDirection::BaseOut
    }
}

impl From<MetDLMMTradeEvent> for TokenTradeEvent {
    fn from(event: MetDLMMTradeEvent) -> Self {
        TokenTradeEvent::MetDLMM(event)
    }
}

impl TryFrom<TokenTradeEvent> for MetDLMMTradeEvent {
    type Error = anyhow::Error;

    fn try_from(value: TokenTradeEvent) -> Result<Self, Self::Error> {
        match value {
            TokenTradeEvent::MetDLMM(event) => Ok(event),
            TokenTradeEvent::PumpFun(_) => Err(anyhow::anyhow!(
                "Cannot extract MetDLMM event from PumpFun TokenTradeEvent"
            )),
            TokenTradeEvent::RayAMMv4(ray_ammv4trade_event) => Err(anyhow::anyhow!(
                "Cannot extract MetDLMM event from RayAMMv4TradeEvent: {:?}",
                ray_ammv4trade_event
            )),
        }
    }
}

impl TokenTradeEvent {
    pub fn timestamp(&self) -> DateTime<Utc> {
        match self {
            TokenTradeEvent::PumpFun(event) => event.base.timestamp,
            TokenTradeEvent::RayAMMv4(event) => event.base.timestamp,
            TokenTradeEvent::MetDLMM(met_dlmmtrade_event) => met_dlmmtrade_event.base.timestamp,
        }
    }

    pub fn base(&self) -> &BaseTradeEvent {
        match self {
            TokenTradeEvent::PumpFun(event) => &event.base,
            TokenTradeEvent::RayAMMv4(event) => &event.base,
            TokenTradeEvent::MetDLMM(event) => &event.base,
        }
    }

    pub fn pumpfun(&self) -> Option<&PumpFunTradeEvent> {
        match self {
            TokenTradeEvent::PumpFun(event) => Some(event),
            TokenTradeEvent::RayAMMv4(_) => None,
            TokenTradeEvent::MetDLMM(_) => None,
        }
    }

    pub fn ray_ammv4(&self) -> Option<&RayAMMv4TradeEvent> {
        match self {
            TokenTradeEvent::PumpFun(_) => None,
            TokenTradeEvent::RayAMMv4(event) => Some(event),
            TokenTradeEvent::MetDLMM(_) => None,
        }
    }

    pub fn met_dlmm(&self) -> Option<&MetDLMMTradeEvent> {
        match self {
            TokenTradeEvent::PumpFun(_) => None,
            TokenTradeEvent::RayAMMv4(_) => None,
            TokenTradeEvent::MetDLMM(event) => Some(event),
        }
    }

    pub fn spot_price(&self) -> Option<f64> {
        match self {
            TokenTradeEvent::PumpFun(event) => {
                Some(event.v_sol_in_bonding_curve.unwrap() / event.v_tokens_in_bonding_curve.unwrap())
            }
            TokenTradeEvent::RayAMMv4(_event) => None,
            TokenTradeEvent::MetDLMM(_event) => None,
        }
    }

    pub fn market_cap_sol(&self) -> Option<f64> {
        match self {
            TokenTradeEvent::PumpFun(event) => event.market_cap_sol,
            TokenTradeEvent::RayAMMv4(_event) => {
                // Placeholder for RayAMMv4 market cap sol calculation
                tracing::warn!("RayAMMv4 market cap sol calculation not implemented: market_cap_sol invoked on RayAMMv4 event and will return None");
                None
            }
            TokenTradeEvent::MetDLMM(_event) => {
                // Placeholder for MetDLMM market cap sol calculation
                tracing::warn!("MetDLMM market cap sol calculation not implemented: market_cap_sol invoked on MetDLMM event and will return None");
                None
            }
        }
    }

    pub fn market_cap_vsol(&self) -> Option<f64> {
        match self {
            TokenTradeEvent::PumpFun(event) => event.v_sol_in_bonding_curve,
            TokenTradeEvent::RayAMMv4(_event) => {
                tracing::warn!("RayAMMv4 market cap vsol calculation not implemented: market_cap_vsol invoked on RayAMMv4 event and will return None");
                None
            }
            TokenTradeEvent::MetDLMM(_event) => {
                tracing::warn!("MetDLMM market cap vsol calculation not implemented: market_cap_vsol invoked on MetDLMM event and will return None");
                None
            }
        }
    }

    pub fn base_token_mint(&self) -> &str {
        match self {
            TokenTradeEvent::PumpFun(event) => &event.mint,
            TokenTradeEvent::RayAMMv4(event) => match event.direction {
                // Selling the base token (input)
                RayAMMv4TradeSwapDirection::BaseIn => &event.input_token_mint,
                // Buying the base token (output)
                RayAMMv4TradeSwapDirection::BaseOut => &event.output_token_mint,
            },
            TokenTradeEvent::MetDLMM(event) => match event.direction {
                // Selling the base token (input)
                MetDLMMSwapDirection::BaseIn => &event.input_token_mint,
                // Buying the base token (output)
                MetDLMMSwapDirection::BaseOut => &event.output_token_mint,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenCreationEvent {
    pub signature: String,
    pub mint: String,
    pub trader_public_key: String,
    pub tx_type: TradeEventType,
    pub initial_buy: f64,
    pub bonding_curve_key: String,
    pub v_tokens_in_bonding_curve: f64,
    pub v_sol_in_bonding_curve: f64,
    pub market_cap_sol: f64,
    pub name: String,
    pub symbol: String,
    pub uri: String,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    pub timestamp: DateTime<Utc>,
    pub dex: Dex,
}

impl TokenCreationEvent {
    pub fn spot_price(&self) -> f64 {
        match self.dex {
            Dex::PumpFun => self.v_sol_in_bonding_curve / self.v_tokens_in_bonding_curve,
            Dex::RayAMMv4 => {
                // Placeholder for RayAMMv4 spot price calculation
                tracing::warn!("RayAMMv4 spot price calculation not implemented");
                0.0
            }
            Dex::MetDLMM => {
                // Placeholder for MetDLMM spot price calculation
                tracing::warn!("MetDLMM spot price calculation not implemented");
                0.0
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
//#[serde(untagged)]
#[serde(rename_all = "camelCase")]
pub enum TokenEvent {
    Create(TokenCreationEvent),
    Buy(TokenTradeEvent),
    Sell(TokenTradeEvent),
    Swap(TokenTradeEvent),
}
