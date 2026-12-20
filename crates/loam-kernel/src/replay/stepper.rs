//! A kernel with no thread and no clock: the replay calls `run_tick`.

use crate::replay::TickRecord;
use crate::tick::State;

/// The tick loop, driven by the caller one tick at a time.
pub struct Stepper {
    pub(crate) state: State,
}

impl Stepper {
    /// Runs one tick as fast as it goes and returns what the tick recorded.
    pub fn step(&mut self) -> Option<TickRecord> {
        self.state.run_tick();
        self.state.tap.as_mut().and_then(|t| t.last.take())
    }
}

impl Stepper {
    /// The world and region of a player, for tests and tools.
    #[must_use]
    pub fn region_of(&self, uuid: uuid::Uuid) -> Option<(String, loam_model::RegionKey)> {
        let entity = self.state.players.get(&uuid)?;
        self.state.parts.region_of(*entity).cloned()
    }
}
