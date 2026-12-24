//! What players hear and see of a change to a block: vanilla's `level_event`, `sound` and
//! `block_event` ([worlds](../../../../docs/design/worlds.md#sounds-and-block-effects)).

/// A sound of a block, in the `blocks` category.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    /// The ID in the `minecraft:sound_event` registry.
    pub id: u32,
    /// How loud; above 1 it also carries farther.
    pub volume: f32,
    /// How high.
    pub pitch: f32,
}

/// One effect at a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// A vanilla level event: sounds and particles that the client knows by number.
    Level {
        /// Such as [`BREAK`].
        event: i32,
        /// What the event takes, such as the state of the broken block.
        data: i32,
    },
    /// A sound.
    Sound(Sound),
    /// A vanilla block event, such as a chest lid.
    Block {
        /// What happens.
        action: u8,
        /// Its argument.
        param: u8,
        /// The ID in the block registry.
        block: u32,
    },
}

impl Effect {
    /// The break of a block of `state`.
    #[must_use]
    pub fn broken(state: u32) -> Option<Self> {
        let data = i32::try_from(state).ok()?;
        Some(Self::Level { event: BREAK, data })
    }
}

/// Level event: a block breaks; the data is its state.
pub const BREAK: i32 = 2001;
/// Level event: lava turns to stone or washes a block away.
pub const FIZZ: i32 = 1501;
/// Level event: an eye of ender goes into an end portal frame.
pub const EYE: i32 = 1503;
/// Level event: an end portal opens; heard everywhere.
pub const END_PORTAL: i32 = 1038;
/// Level event: the listener goes through a portal.
pub const TRAVEL: i32 = 1032;

/// What a container shows when its screen opens or closes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lid {
    /// The sound, if it has one; its pitch is the lowest of a range of 0.1.
    pub sound: Option<Sound>,
    /// The block ID of a block event with the number of viewers, such as a chest's.
    pub event: Option<u32>,
    /// The state to set, such as the open barrel.
    pub state: Option<u32>,
}
