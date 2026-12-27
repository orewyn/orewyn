//! What players hear and see of a change to a block: vanilla's `level_event`, `sound` and
//! `block_event` ([worlds](../../../../docs/design/worlds.md#sounds-and-block-effects)).

use crate::world::ticks::TickRandom;

/// A sound.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    /// The ID in the `minecraft:sound_event` registry.
    pub id: u32,
    /// How loud the sound is. A volume above 1 also makes it carry farther.
    pub volume: f32,
    /// How high, before [`Self::vary`].
    pub pitch: f32,
    /// How the pitch differs from one play to the next.
    pub vary: Vary,
}

/// The random part of a pitch, rolled once for all who hear the sound.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Vary {
    /// Always the same.
    #[default]
    No,
    /// From 0 to this much higher, each as likely.
    Up(f32),
    /// At most this much higher or lower, most likely not at all.
    Around(f32),
}

/// A number from 0 to 1, without 1.
#[allow(clippy::cast_precision_loss, reason = "24 bits fit in a float exactly")]
fn unit(random: &mut TickRandom) -> f32 {
    (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
}

impl Sound {
    /// The sound with the pitch of one play.
    #[must_use]
    pub fn rolled(self, random: &mut TickRandom) -> Self {
        let add = match self.vary {
            Vary::No => 0.0,
            Vary::Up(range) => unit(random) * range,
            Vary::Around(range) => (unit(random) - unit(random)) * range,
        };
        Self {
            pitch: self.pitch + add,
            vary: Vary::No,
            ..self
        }
    }
}

/// One effect at a block.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// A vanilla level event: sounds and particles that the client knows by number.
    Level {
        /// Such as [`BREAK`].
        event: i32,
        /// What the event takes, such as the state of the broken block.
        data: i32,
    },
    /// A level event that the client of the player who acts has shown itself already.
    Particles {
        /// The level event.
        event: i32,
    },
    /// A sound of a block, in the `blocks` category.
    Sound(Sound),
    /// A sound of a block in the `records` category, as a note block's.
    Record(Sound),
    /// A sound that the player who acts makes: from where they stand, in the `players`
    /// category.
    PlayerSound(Sound),
    /// The `trail` particle, which flies from the middle of the block to `target`.
    Trail {
        /// Where it flies to.
        target: [f64; 3],
        /// As `0xRRGGBB`.
        color: u32,
        /// How long it flies.
        ticks: u32,
    },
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

/// Level event: a block breaks. The data is its state.
pub const BREAK: i32 = 2001;
/// Level event: a jukebox starts a song. The data is its number.
pub const JUKEBOX_PLAY: i32 = 1010;
/// Level event: a jukebox falls silent.
pub const JUKEBOX_STOP: i32 = 1011;
/// Level event: bone meal is used. The data is the number of particles.
pub const BONE_MEAL: i32 = 1505;
/// Level event: lava turns to stone or washes a block away.
pub const FIZZ: i32 = 1501;
/// Level event: an eye of ender goes into an end portal frame.
pub const EYE: i32 = 1503;
/// Level event: an end portal opens. It is heard everywhere.
pub const END_PORTAL: i32 = 1038;
/// Level event: the listener goes through a portal.
pub const TRAVEL: i32 = 1032;

/// The sounds of note blocks, bells, copper bulbs and big dripleaves, and the block IDs of their block
/// events.
#[derive(Debug, Clone, PartialEq)]
pub struct Signals {
    /// The sound of each instrument, by vanilla's ordinal of it.
    pub notes: [Option<u32>; 27],
    /// The sound of a bell.
    pub bell: u32,
    /// The sounds of a copper bulb that goes out and that lights.
    pub bulb: [u32; 2],
    /// The sounds of a shelf that loses its signal and that gains one.
    pub shelf: [u32; 2],
    /// The sounds of a big dripleaf that tilts down and that comes up.
    pub dripleaf: [u32; 2],
    /// The ID of `note_block` in the block registry.
    pub note_block: u32,
    /// The ID of `bell` in the block registry.
    pub bell_block: u32,
}

/// What a container shows when its screen opens or closes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lid {
    /// The sound, if it has one.
    pub sound: Option<Sound>,
    /// The block ID of a block event with the number of viewers, such as a chest's.
    pub event: Option<u32>,
    /// The state to set, such as the open barrel.
    pub state: Option<u32>,
}
