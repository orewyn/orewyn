//! Rain and thunder, as a client is told them by game events.

use crate::model::WeatherShown;
use crate::protocol::generated::play::clientbound::GameEvent;
use crate::protocol::marker;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

const START_RAINING: u8 = 1;
const STOP_RAINING: u8 = 2;
const RAIN_LEVEL: u8 = 7;
const THUNDER_LEVEL: u8 = 8;

/// One game event of the weather.
pub(crate) async fn send(io: &mut Io<marker::Play>, shown: WeatherShown) -> Result<(), EdgeError> {
    let (event, param) = match shown {
        WeatherShown::Raining(true) => (START_RAINING, 0.0),
        WeatherShown::Raining(false) => (STOP_RAINING, 0.0),
        WeatherShown::Rain(level) => (RAIN_LEVEL, level),
        WeatherShown::Thunder(level) => (THUNDER_LEVEL, level),
    };
    io.send(&GameEvent { event, param }).await
}
