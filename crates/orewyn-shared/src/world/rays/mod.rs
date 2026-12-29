//! What a plugin asks of `host:rays/query` and what comes back, with their byte forms: the
//! first block or entity that a line meets.

use crate::world::{BlockPos, Vec3};
use alloc::string::String;
use alloc::vec::Vec;

use crate::world::behaviour::Side;

mod wire;

/// The most rays in one call.
pub const MAX_RAYS: usize = 4096;

/// The most blocks that the rays of one call can cross together. A ray crosses at most the sum of
/// its way along the three axes, and three.
pub const MAX_RAY_BLOCKS: usize = 65_536;

/// The most entries of each of [`Blocks::through`], [`Entities::kinds`] and
/// [`Entities::skip`].
pub const MAX_RAY_FILTERS: usize = 64;

/// Which shape of a block a ray meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// The shape that the crosshair meets: flowers, torches and levers too.
    #[default]
    Outline,
    /// The shape that stops an entity: a ray passes what one walks through.
    Collision,
}

/// Which fluids a ray meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fluids {
    /// It passes all of them.
    #[default]
    None,
    /// Water and lava sources, as an empty bucket does.
    Sources,
    /// Flowing fluids too.
    Any,
}

/// The blocks that a ray can hit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blocks {
    /// The shape of each block.
    pub shape: Shape,
    /// The fluids that stop the ray.
    pub fluids: Fluids,
    /// Block state IDs that the ray passes through, such as those of glass.
    pub through: Vec<u32>,
}

/// The entities that a ray can hit: players too, spectators and the dead left out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entities {
    /// How far each box is widened on every side, for a thick ray.
    pub margin: f32,
    /// Entity types without `minecraft:`, `player` for players. It is empty for all but `item` and
    /// `experience_orb`, which a ray hits only when they are named.
    pub kinds: Vec<String>,
    /// UUIDs that the ray passes, such as that of who shoots.
    pub skip: Vec<u128>,
}

/// A line from one point to another, and what stops it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ray {
    /// Where it starts.
    pub from: Vec3,
    /// Where it ends.
    pub to: Vec3,
    /// The blocks that stop it. `None` is to pass all blocks.
    pub blocks: Option<Blocks>,
    /// The entities that stop it. `None` is to pass all entities.
    pub entities: Option<Entities>,
}

impl Ray {
    /// A ray that the outline shapes of blocks stop, and nothing else.
    #[must_use]
    pub fn new(from: impl Into<Vec3>, to: impl Into<Vec3>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            blocks: Some(Blocks::default()),
            entities: None,
        }
    }

    /// The ray, stopped by all entities too.
    #[must_use]
    pub fn and_entities(mut self) -> Self {
        self.entities.get_or_insert_default();
        self
    }
}

/// The block that a ray meets first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockHit {
    /// The position of the block.
    pub pos: BlockPos,
    /// The side that the ray enters by.
    pub face: Side,
    /// Where the ray meets it.
    pub point: Vec3,
    /// The block state ID.
    pub state: u32,
}

/// The entity that a ray meets first.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityHit {
    /// Its UUID. For a player it is the UUID of the player.
    pub uuid: u128,
    /// The entity type without `minecraft:`. It is `player` for a player.
    pub kind: String,
    /// The number, when the plugin that asks spawned it.
    pub number: Option<u32>,
    /// The slot and generation of the player handle, for a player.
    pub player: Option<(u32, u32)>,
    /// The side of its box that the ray enters by.
    pub face: Side,
    /// Where the ray meets its box.
    pub point: Vec3,
}

/// What stops a ray.
#[derive(Debug, Clone, PartialEq)]
pub enum RayHit {
    /// A block, or a fluid.
    Block(BlockHit),
    /// An entity or a player.
    Entity(EntityHit),
}
