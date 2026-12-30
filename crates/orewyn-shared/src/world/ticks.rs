//! Ticks of blocks: the scheduled ticks that a chunk keeps and the order in which they run. It also
//! has the random source of a tick, and what a block does when it ticks.

use crate::world::Vec3;
use crate::world::behaviour::{Effect, Pos};
use crate::world::pos::BlockPos;
use crate::world::prelude::*;

/// The order of scheduled ticks that are due in the same tick: the first variant runs first.
/// The names and numbers are vanilla's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TickPriority {
    /// -3.
    ExtremelyHigh,
    /// -2.
    VeryHigh,
    /// -1.
    High,
    /// 0.
    #[default]
    Normal,
    /// 1.
    Low,
    /// 2.
    VeryLow,
    /// 3.
    ExtremelyLow,
}

impl TickPriority {
    const ALL: [Self; 7] = [
        Self::ExtremelyHigh,
        Self::VeryHigh,
        Self::High,
        Self::Normal,
        Self::Low,
        Self::VeryLow,
        Self::ExtremelyLow,
    ];

    /// Vanilla's number, -3 to 3, as chunk data holds it.
    #[must_use]
    pub const fn value(self) -> i8 {
        self as i8 - 3
    }

    /// The priority of a number. A number outside -3 to 3 is taken as the nearest one.
    #[must_use]
    pub fn from_value(value: i32) -> Self {
        let at = usize::try_from(value.saturating_add(3).max(0)).unwrap_or(0);
        Self::ALL.get(at).copied().unwrap_or(Self::ExtremelyLow)
    }
}

/// A scheduled tick as chunk data holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTick {
    /// Where.
    pub pos: BlockPos,
    /// The block or fluid that asked for the tick, such as `minecraft:water`.
    pub name: String,
    /// Ticks until it is due, counted from the save. It is negative for a tick that is overdue.
    pub delay: i32,
    /// Its priority.
    pub priority: TickPriority,
}

/// The scheduled ticks of a chunk, in the order that chunk data lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChunkTicks {
    /// Ticks of blocks.
    pub blocks: Vec<SavedTick>,
    /// Ticks of fluids.
    pub fluids: Vec<SavedTick>,
}

impl ChunkTicks {
    /// Whether the chunk has no tick.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.fluids.is_empty()
    }
}

/// The random source of one tick (`SplitMix64`). The same seed gives the same numbers, so a
/// replay matches. The numbers are not vanilla's.
#[derive(Debug, Clone)]
pub struct TickRandom(u64);

impl TickRandom {
    /// A source for a seed made of several parts, such as a world seed, a place and a tick.
    #[must_use]
    pub fn new(parts: &[u64]) -> Self {
        let mut random = Self(0);
        for part in parts {
            random.0 ^= part;
            random.0 = random.next_u64();
        }
        random
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `bound` - 1. The number is 0 for a bound of 0.
    pub fn next_below(&mut self, bound: u32) -> u32 {
        let high = self.next_u64() >> 32;
        u32::try_from((high * u64::from(bound)) >> 32).unwrap_or(0)
    }

    /// A number from `min` to `max`, both included.
    pub fn next_between(&mut self, min: i32, max: i32) -> i32 {
        let span = u32::try_from(max.saturating_sub(min)).unwrap_or(0);
        min.saturating_add_unsigned(self.next_below(span.saturating_add(1)))
    }
}

/// Why a block changes by itself. Each cause is an event that a plugin can cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A fluid moves into a block: `orewyn:block/flow`.
    Flow,
    /// A block spreads to another, such as fire or grass: `orewyn:block/spread`.
    Spread,
    /// A block grows, such as a crop or a tree: `orewyn:block/grow`.
    Grow,
    /// Fire burns a block away or takes its place: `orewyn:block/burn`.
    Burn,
    /// A new fire appears in air: `orewyn:block/ignite`.
    Ignite,
    /// A block melts, dies or dries: `orewyn:block/fade`.
    Fade,
    /// Lava or concrete powder sets into a solid block: `orewyn:block/form`.
    Form,
    /// Leaves decay away from logs: `orewyn:block/decay`.
    Decay,
    /// A piston moves: `orewyn:block/piston`. The number and the parameter of the block event
    /// that moves it.
    Piston(u8, u8),
    /// An explosion takes a block: `orewyn:block/explode`. With a radius, the block's loot
    /// decays by it, as under vanilla's `*_explosion_drop_decay` rules.
    Explosion(Option<u8>),
}

/// One change that plugins decide on, as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Why.
    pub cause: Cause,
    /// The block that causes it.
    pub from: Pos,
    /// The states to set, in order, all or none. The event names the first position.
    pub blocks: Vec<(Pos, u32)>,
}

/// A mob that leaves a bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct Released {
    /// The kind without the namespace.
    pub kind: &'static str,
    /// Where it appears.
    pub at: Vec3,
    /// The components of the bucket's item, as network NBT. The kernel fills them in: a
    /// block provider knows the item by name only.
    pub components: Vec<u8>,
}

/// What a tick of a block, or a use of an item, does. The kernel sets `blocks`, then
/// `changes`, then schedules the ticks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reaction {
    /// Blocks that drop their loot because `blocks` puts something else in their place, as when
    /// a bucket pours water over a torch. What players hear and see of it is in `effects`.
    pub washes: Vec<Pos>,
    /// The states to set, in order. Each updates its neighbours.
    pub blocks: Vec<(Pos, u32)>,
    /// The changes that plugins can cancel.
    pub changes: Vec<Change>,
    /// Block ticks to schedule, for the block that is then at the position.
    pub ticks: Vec<(Pos, u32, TickPriority)>,
    /// Fluid ticks to schedule, for the fluid that is then at the position.
    pub fluid_ticks: Vec<(Pos, u32, TickPriority)>,
    /// Blocks that start to fall.
    pub falls: Vec<Pos>,
    /// Blocks that break and drop their loot, as when their support goes.
    pub breaks: Vec<Pos>,
    /// Blocks that go without sight or sound and drop their loot, as leaves that decay.
    pub decays: Vec<Pos>,
    /// TNT that is lit: it turns into primed TNT, unless the `tnt_explodes` rule is off.
    pub primes: Vec<Pos>,
    /// What players hear and see that the blocks do not tell by themselves.
    pub effects: Vec<(Pos, Effect)>,
    /// Items, by name, that drop one each above the position. Only a click drops them.
    pub spills: Vec<(Pos, String)>,
    /// Items, by name, that the player who clicked gets, one each, as much as fits.
    pub gives: Vec<String>,
    /// Mobs that appear: the kind without the namespace, where, and the yaw.
    pub spawns: Vec<(&'static str, Vec3, f32)>,
    /// Mobs that leave a bucket, which never despawn.
    pub releases: Vec<Released>,
    /// The food that the player who clicked eats, by its name without the namespace.
    pub eats: Option<&'static str>,
}

impl Reaction {
    /// Gives the mobs that leave a bucket what the item of that bucket holds.
    pub fn release_with(&mut self, components: &[u8]) {
        for released in &mut self.releases {
            released.components = components.to_vec();
        }
    }
}
