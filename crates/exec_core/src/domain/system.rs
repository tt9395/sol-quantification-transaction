use trading_types::TokenEvent;

use crate::{
    domain::TimerEvent, execution::ExecutionEvent, position::PositionEvent, signal::TradableSignal,
};

#[derive(Debug)]
pub enum SystemEvent {
    Token(TokenEvent),
    Timer(TimerEvent),
    Signal(Box<dyn TradableSignal>),
    Position(PositionEvent),
    Execution(ExecutionEvent),
}
