//! What the natural spawn cycle of a world needs and answers. The kernel owns the mobs and runs the
//! cycle once a tick. A provider decides what spawns and what despawns
//! ([ADR-0275](../../../../docs/adr/ADR-0275-the-spawn-cycle.md)).

use crate::world::{BlockPos, Vec3};
use alloc::sync::Arc;

use crate::world::prelude::*;

use crate::world::ChunkPos;
use crate::world::behaviour::BlockView;
use crate::world::border::Bounds;
use crate::world::heightmap::HeightmapKind;
use crate::world::physics::Aabb;

mod category;
mod looks;
mod structures;

pub use category::Category;
pub use looks::{Group, Looks};
pub use structures::{ChunkBounds, StructureBounds};

/// The most of one group of a spawn rule or list.
pub const MAX_GROUP: u32 = 16;
/// The largest weight of a spawn rule or of a mob of a list.
pub const MAX_WEIGHT: u32 = 10_000;

/// The natural spawning that a plugin declares for a mob of its own, as one entry of a
/// biome's spawn list
/// ([ADR-0418](../../../../../docs/adr/ADR-0418-plugin-mobs-join-the-spawn-cycle.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnRule {
    /// The vanilla type that the mob looks like, without `minecraft:`. Its body and the blocks it
    /// can stand on are the type's.
    pub looks: String,
    /// The caps it counts towards, and how it despawns.
    pub category: Category,
    /// Its weight in the spawn lists of its biomes.
    pub weight: u32,
    /// The least and most that appear together.
    pub group: (u32, u32),
    /// The biomes it appears in: `namespace:name`, or `#namespace:tag`.
    pub biomes: Vec<String>,
    /// The structures whose spawn list it is on: `namespace:name`. It has at least one
    /// biome or structure.
    pub structures: Vec<String>,
    /// The blocks below its feet, `namespace:name` or `#namespace:tag`. It is empty for any that
    /// the type can stand on.
    pub blocks: Vec<String>,
    /// The least and most block height of its feet.
    pub height: (i32, i32),
    /// The least and most light where it appears, with the sky dimmed by the time of day.
    pub light: (u8, u8),
    /// The least and most sky light, as stored, whatever the time of day.
    pub sky_light: (u8, u8),
    /// The least and most light from blocks.
    pub block_light: (u8, u8),
}

/// The world as the spawn cycle reads it.
pub trait SpawnView: BlockView {
    /// The first empty height above the highest block of a column that is not air. `None`
    /// where no chunk is full.
    fn top(&self, x: i32, z: i32) -> Option<i32>;

    /// The first free height of a column by one of the heightmaps. `None` where no chunk is
    /// full.
    fn surface(&self, x: i32, z: i32, kind: HeightmapKind) -> Option<i32>;

    /// The lowest block height of the world.
    fn min_y(&self) -> i32;

    /// The highest block height of the world.
    fn max_y(&self) -> i32;

    /// Whether a thunderstorm darkens the sky for monsters.
    fn thundering(&self) -> bool {
        false
    }

    /// The structure starts that reach `chunk`, as far as they are known.
    fn structures_at(&self, _chunk: ChunkPos) -> Vec<Arc<StructureBounds>> {
        Vec::new()
    }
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
    pub players: &'a [Vec3],
    /// The mobs that count towards the caps.
    pub mobs: &'a [Counted<'a>],
    /// The rules of the plugins that see this world.
    pub rules: &'a [&'a SpawnRule],
    /// The bodies that a new mob must not overlap: every player and living entity.
    pub bodies: &'a [Aabb],
    /// The chunks that are simulated, where mobs can appear, in the order of x, then z.
    pub chunks: &'a [ChunkPos],
    /// The world spawn point, which mobs keep away from.
    pub spawn_point: Option<Vec3>,
    /// The world border.
    pub border: Bounds,
    /// Whether monsters spawn: the game rule `spawn_monsters`.
    pub monsters: bool,
}

/// One mob that counts towards the caps.
#[derive(Debug, Clone, Copy)]
pub struct Counted<'a> {
    /// Its entity type, without `minecraft:`.
    pub kind: &'a str,
    /// The category of a plugin mob. `None` takes the one of its type.
    pub category: Option<Category>,
    /// The position of its feet.
    pub position: Vec3,
}

/// A mob that the cycle spawns.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMob {
    /// Its entity type, without `minecraft:`.
    pub kind: String,
    /// The position of its feet.
    pub position: Vec3,
    /// The direction it faces, in degrees.
    pub yaw: f32,
    /// The width of its body.
    pub width: f64,
    /// The height of its body.
    pub height: f64,
    /// The index in [`Cycle::rules`] of the plugin rule that it spawned by.
    pub rule: Option<usize>,
    /// How it looks. `None` is for one of no group, whose looks are asked for when it is added.
    pub looks: Option<Looks>,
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
    /// The category of a plugin mob. `None` takes the one of its type.
    pub category: Option<Category>,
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
    /// What the chunk data that the model does not hold, [`crate::world::Chunk::opaque`],
    /// says about structures. The kernel keeps the answer for [`SpawnView::structures_at`].
    fn structures(&self, opaque: &[u8]) -> ChunkBounds;

    /// Whether `structure` has lists of its own, so that the cycle has to know where it is.
    fn lists_for(&self, structure: &str) -> bool;

    /// The mobs that appear in this tick, in the order in which they appear.
    fn cycle(&self, view: &dyn SpawnView, cycle: &Cycle<'_>) -> Vec<NewMob>;

    /// How much the idle time of a mob at `position` grows in one tick.
    fn idle_step(
        &self,
        view: &dyn SpawnView,
        kind: &str,
        category: Option<Category>,
        position: Vec3,
    ) -> u32;

    /// Whether a spawner can put a mob of type `kind`, without `minecraft:`, with its feet at
    /// `feet`. Nothing must be in the way there. Unless the spawner brings `custom` rules of its
    /// own, the rules of the type must also allow the place. `cycle` gives the seed, the tick, the
    /// players and the bodies.
    fn spawner_allows(
        &self,
        view: &dyn SpawnView,
        cycle: &Cycle<'_>,
        kind: &str,
        feet: Vec3,
        custom: bool,
    ) -> bool;

    /// The width and height of a type that the cycle knows, by its name without `minecraft:`.
    fn size(&self, kind: &str) -> Option<[f64; 2]>;

    /// How a mob of type `kind` looks that is new at `pos`, decided as vanilla does. `roll` is a
    /// random number. `group` is what the mobs before it in its group or herd have in common, which
    /// this one joins.
    fn looks(
        &self,
        _view: &dyn SpawnView,
        _kind: &str,
        _pos: BlockPos,
        _roll: u64,
        _group: &mut Group,
    ) -> Looks {
        Looks::default()
    }

    /// Whether a type is a monster, which a peaceful world does not let appear.
    fn monster(&self, kind: &str) -> bool;

    /// Whether a mob of type `kind`, without `minecraft:`, despawns.
    fn fate(&self, kind: &str, mob: &Watched) -> Fate;

    /// The animals that appear with the newly generated, lit chunk at `chunk`. `cycle` gives the
    /// seed, the time and the border. Its players, mobs and chunks are not read.
    fn generation(&self, view: &dyn SpawnView, cycle: &Cycle<'_>, chunk: ChunkPos) -> Vec<NewMob>;
}
