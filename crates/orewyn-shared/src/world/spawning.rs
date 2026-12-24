//! What the natural spawn cycle of a world needs and answers: the kernel owns the mobs and
//! runs the cycle once a tick, and a provider decides what spawns and what despawns
//! ([ADR i0207](../../../../docs/adr/i0207-the-spawn-cycle.md)).

use crate::world::prelude::*;

use crate::world::ChunkPos;
use crate::world::behaviour::BlockView;
use crate::world::border::Bounds;
use crate::world::physics::Aabb;

/// The world as the spawn cycle reads it.
pub trait SpawnView: BlockView {
    /// The first empty height above the highest block of a column that is not air. `None`
    /// where no chunk is full.
    fn top(&self, x: i32, z: i32) -> Option<i32>;

    /// The lowest block height of the world.
    fn min_y(&self) -> i32;
}

/// What one cycle of one world starts from.
#[derive(Debug, Clone, Copy)]
pub struct Cycle<'a> {
    /// The seed of the world.
    pub seed: i64,
    /// The tick.
    pub tick: u64,
    /// The time of day, counted on across days.
    pub day_time: u64,
    /// The feet of each player who is no spectator.
    pub players: &'a [[f64; 3]],
    /// The mobs that count towards the caps, by type without `minecraft:`, and position.
    pub mobs: &'a [(&'a str, [f64; 3])],
    /// The bodies that no new mob may overlap: every player and living entity.
    pub bodies: &'a [Aabb],
    /// The chunks that are simulated, where mobs may appear, in the order of x, then z.
    pub chunks: &'a [ChunkPos],
    /// The world spawn point, which mobs keep away from.
    pub spawn_point: Option<[f64; 3]>,
    /// The world border.
    pub border: Bounds,
    /// Whether monsters spawn: the game rule `spawn_monsters`.
    pub monsters: bool,
}

/// A mob that the cycle spawns.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMob {
    /// Its entity type, without `minecraft:`.
    pub kind: String,
    /// The position of its feet.
    pub position: [f64; 3],
    /// The direction it faces, in degrees.
    pub yaw: f32,
    /// The width of its body.
    pub width: f64,
    /// The height of its body.
    pub height: f64,
}

/// What is known of a mob when the cycle asks whether it stays.
#[derive(Debug, Clone, Copy)]
pub struct Watched {
    /// The square of the distance to the nearest player who is no spectator.
    pub distance_sq: f64,
    /// Ticks since it spawned.
    pub age: u32,
    /// Ticks since a player was last near.
    pub idle: u32,
    /// A number that is random for this mob and tick.
    pub roll: u64,
}

/// What happens to a mob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It stays.
    Stays,
    /// It stays, and a player is near: its idle time starts again.
    Near,
    /// It despawns.
    Gone,
}

/// The natural spawning of a world.
pub trait Spawning: Send + Sync {
    /// The mobs that appear in this tick, in the order in which they appear.
    fn cycle(&self, view: &dyn SpawnView, cycle: &Cycle<'_>) -> Vec<NewMob>;

    /// How much the idle time of a mob at `position` grows in one tick.
    fn idle_step(&self, view: &dyn SpawnView, kind: &str, position: [f64; 3]) -> u32;

    /// The width and height of a type that the cycle knows, by its name without `minecraft:`.
    fn size(&self, kind: &str) -> Option<(f64, f64)>;

    /// Whether a type is a monster, which a peaceful world does not let appear.
    fn monster(&self, kind: &str) -> bool;

    /// Whether a mob of type `kind`, without `minecraft:`, despawns.
    fn fate(&self, kind: &str, mob: &Watched) -> Fate;
}
