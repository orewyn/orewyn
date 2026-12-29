//! What one run of the swarm does.

/// When the players arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// All at tick 0.
    AtOnce,
    /// One after the other, spread evenly over a number of ticks.
    Ramp {
        /// The spread.
        over_ticks: u32,
    },
    /// Each at a seeded random tick of a window.
    SeededJitter {
        /// The window.
        window_ticks: u32,
    },
}

/// One behaviour, run by every player of a swarm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Load {
    /// The behaviour, by ID.
    pub behaviour: String,
    /// When the players arrive.
    pub arrive: Arrival,
    /// Overrides the burst of every `send` step.
    pub burst: Option<u32>,
    /// The seed of the schedule.
    pub seed: u64,
    /// How many ticks the run lasts.
    pub ticks: u32,
}
