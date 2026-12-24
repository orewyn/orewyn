//! What a lightning event carries.

/// What brings a bolt down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightningCause {
    /// A thunderstorm.
    Weather,
    /// A trident with channeling.
    Channeling,
    /// The `summon` command.
    Command,
    /// The bolt that springs a skeleton trap.
    Trap,
}

/// What a lightning event carries (`orewyn:world/lightning-strike`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightningCall {
    /// The block that the bolt comes down in.
    pub position: [i32; 3],
    /// What brings it down.
    pub cause: LightningCause,
    /// The number of the strike that waits for the answer.
    pub number: u64,
}
