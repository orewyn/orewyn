//! `weather-ticks` of the behaviour export.

use orewyn_shared::world::behaviour::Falls;
use wasmtime::component::{ComponentType, Lower};

use super::{BEHAVIOURS, Done};
use crate::kernel::{Lent, PluginFault, WeatherColumn};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::host_level::WitWorld;

/// `precipitation` of the behaviour.
#[derive(Clone, Copy, ComponentType, Lower)]
#[component(enum)]
#[repr(u8)]
enum WitFalls {
    #[component(name = "nothing")]
    Nothing,
    #[component(name = "rain")]
    Rain,
    #[component(name = "snow")]
    Snow,
}

/// `weather-column` of the behaviour.
#[derive(Clone, Copy, ComponentType, Lower)]
#[component(record)]
struct WitColumn {
    at: u64,
    falls: WitFalls,
}

impl From<&WeatherColumn> for WitColumn {
    fn from(c: &WeatherColumn) -> Self {
        let falls = match c.falls {
            Falls::Nothing => WitFalls::Nothing,
            Falls::Rain => WitFalls::Rain,
            Falls::Snow => WitFalls::Snow,
        };
        Self { at: c.at, falls }
    }
}

type Columns<'a> = (WitWorld, u64, &'a [WitColumn]);

impl Cell {
    /// Calls `weather-ticks`.
    pub(crate) fn weather_ticks(
        &mut self,
        level: &Lent,
        seed: u64,
        columns: &[WeatherColumn],
    ) -> Result<(), PluginFault> {
        let columns: Vec<WitColumn> = columns.iter().map(WitColumn::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Columns<'_> { (world, seed, &columns) };
            copy.with_level::<_, Done>(level, BEHAVIOURS, "weather-ticks", params)
                .map(|(r,)| r)
        })
    }
}
