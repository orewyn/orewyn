//! A kernel with no thread and no clock: the replay calls `run_tick`.

use crate::replay::TickRecord;
use crate::tick::State;

/// The tick loop, driven by the caller one tick at a time.
pub struct Stepper {
    pub(crate) state: State,
}

impl Stepper {
    /// Sets the chunk jobs that each world runs in the next ticks, as the recording counted
    /// them. A world that `jobs` does not name runs none.
    pub fn set_chunk_jobs(&mut self, jobs: &std::collections::BTreeMap<String, u32>) {
        for (world, chunks) in &mut self.state.chunks {
            chunks.replay_jobs(jobs.get(world).copied().unwrap_or(0));
        }
    }

    /// Runs one tick as fast as it goes and returns what the tick recorded.
    pub fn step(&mut self) -> Option<TickRecord> {
        self.state.run_tick();
        self.state.tap.as_mut().and_then(|t| t.last.take())
    }
}

impl Stepper {
    /// The world and region of a player, for tests and tools.
    #[must_use]
    pub fn region_of(&self, uuid: uuid::Uuid) -> Option<(String, orewyn_model::RegionKey)> {
        let entity = self.state.players.get(&uuid)?;
        self.state.parts.region_of(*entity).cloned()
    }
}
