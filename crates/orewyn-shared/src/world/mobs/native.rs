//! What a native mob sees of its world and answers in one tick, and who makes its mind
//! ([ADR-0240](https://github.com/orewyn/orewyn/blob/main/docs/adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md)).
//! The instance implements [`MobWorld`]. The mobs implement the two other traits.

mod steps;

pub use steps::{Curl, Graze, Jet};

use alloc::string::String;

use super::{MobAction, MobAttributes, MobClick, MobItem, MobNear, MobStack};
use crate::world::paths::{FoundPath, PathQuery};
use crate::world::{BlockPos, Vec3};

/// A player that mobs can notice: no spectator and not dead.
#[derive(Debug, Clone, PartialEq)]
pub struct MobPlayer {
    /// Tells the players apart.
    pub id: u128,
    /// Where its feet are.
    pub feet: Vec3,
    /// The height of its eyes, as a world position.
    pub eye_y: f64,
    /// The items in its main and off hand.
    pub held: [Option<String>; 2],
    /// It sprints or rides, which scares a mob that rolls up.
    pub frightening: bool,
    /// No shy mob runs from them: they are in creative mode, or the world is peaceful.
    pub harmless: bool,
}

/// Another mob of the same kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MobPeer {
    /// Tells the mobs apart.
    pub id: u128,
    /// Where its feet are.
    pub feet: Vec3,
    /// It is a baby.
    pub baby: bool,
    /// It is in love.
    pub in_love: bool,
}

/// The entrance of a hive with room for a bee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobHive {
    /// The hive or nest.
    pub hive: BlockPos,
    /// The block before its entrance.
    pub door: BlockPos,
}

/// What a look around found for a mob that forages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobSurroundings {
    /// The nearest flower.
    pub flower: Option<BlockPos>,
    /// The nearest hive with room.
    pub hive: Option<MobHive>,
}

/// What a mob that lives in a hive senses besides the rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MobForage {
    /// It carries nectar.
    pub nectar: bool,
    /// It is night or it rains.
    pub homeward: bool,
    /// In the ticks in which it looked around.
    pub found: Option<MobSurroundings>,
}

/// Where a mob is at the start of a tick.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub struct MobSenses<'a> {
    /// Where its feet are.
    pub feet: Vec3,
    /// Its velocity after the physics of the last tick and what pushed it since, in blocks a
    /// tick. Set it with [`Jet::Push`](super::Jet::Push).
    pub velocity: Vec3,
    /// Where its body faces, in degrees.
    pub yaw: f32,
    /// Its width, height and eye height.
    pub size: [f32; 3],
    /// It stands on a block.
    pub on_ground: bool,
    /// The players of its world.
    pub players: &'a [MobPlayer],
    /// Tells it apart from its peers.
    pub id: u128,
    /// It is a baby.
    pub baby: bool,
    /// It is in love.
    pub in_love: bool,
    /// The mobs of its kind in its world, itself among them.
    pub peers: &'a [MobPeer],
    /// The feet of whoever holds its leash: a player or a knot on a fence.
    pub leash: Option<Vec3>,
    /// It was hurt a moment ago.
    pub hurt: bool,
    /// Something alive hit it in the last seconds.
    pub attacked: bool,
    /// It is rolled up, or about to be, as what clients see says.
    pub curled: bool,
    /// The feet of the undead mobs of its world, for one that rolls up.
    pub undead: &'a [Vec3],
    /// It was told to sit.
    pub sitting: bool,
    /// The feet of its owner, when they are in its world and no spectator.
    pub owner: Option<Vec3>,
    /// The feet of the player who hurt it a moment ago.
    pub threat: Option<Vec3>,
    /// The feet of whom it is angry at.
    pub target: Option<Vec3>,
    /// It sees whom it goes for now.
    pub sees_target: bool,
    /// Something lit its fuse for good, for a mob that explodes.
    pub ignited: bool,
    /// The feet of the mobs of its world that it runs from.
    pub feared: &'a [Vec3],
    /// For a mob that lives in a hive.
    pub forage: Option<MobForage>,
    /// It breaks wooden doors now: one that can, in a hard world.
    pub breaks_doors: bool,
    /// The mobs of other types near it, the nearest first, at most
    /// [`MOBS_NEAR`](super::MOBS_NEAR). Only the mobs of a plugin are told.
    pub near: &'a [MobNear],
    /// The player or mob that hit it in the last seconds. Only the mobs of a plugin are
    /// told.
    pub hurt_by: Option<u128>,
    /// The loose items near it that its type wants, the nearest first, at most
    /// [`MOB_ITEMS`](super::MOB_ITEMS). Only the mobs of a plugin are told.
    pub items: &'a [MobItem],
    /// What it holds in its main hand. Only the mobs of a plugin are told.
    pub held: Option<&'a MobStack>,
    /// A player who clicked it since its last tick, with an item or an empty hand that its
    /// type answers.
    pub clicked: Option<&'a MobClick>,
    /// The players who ride it, the one who steers first. Only the mobs of a plugin are
    /// told.
    pub riders: &'a [u128],
    /// The rider who steers holds the forward key, as to get a sitting camel up. Only the
    /// mobs of a plugin are told.
    pub pushed: bool,
    /// It has an owner. Only the mobs of a plugin are told, as the two below.
    pub tamed: bool,
    /// What it has of its own. `None` until its mind gives it some.
    pub attributes: Option<MobAttributes>,
    /// What its parents have, for a baby of two that had their own, until it has its own.
    pub parents: Option<[MobAttributes; 2]>,
    /// The name of the variant that it was given, such as `blue` of an axolotl. It comes
    /// from its mind, a bucket, its parents or a save. `None` for a mob that was never
    /// given one, which shows the first. Only the mobs of a plugin are told.
    pub variant: Option<&'a str>,
    /// The dye colour of a sheep or a dyed shulker, such as `light_blue`. A sheep that was
    /// never dyed is `white`. `None` for other types. Only the mobs of a plugin are told, as
    /// the two below.
    pub color: Option<&'a str>,
    /// Shears took the wool of a sheep or the mushrooms of a bogged.
    pub sheared: bool,
    /// The colours of its parents, for a baby of two that had one, until its mind gives it a
    /// `color` look.
    pub parent_colors: Option<[&'a str; 2]>,
    /// It rests after a baby or a [`duplicate`](MobAction::duplicate). Only the mobs of a
    /// plugin are told, as the two below.
    pub resting: bool,
    /// The note block nearest to it that played since its last tick, within
    /// [`NOTE_RANGE`](super::NOTE_RANGE) blocks and with no wool between.
    pub note: Option<BlockPos>,
    /// The nearest jukebox that plays a song now, within
    /// [`JUKEBOX_RANGE`](super::JUKEBOX_RANGE) blocks.
    pub jukebox: Option<BlockPos>,
}

/// The blocks and paths that a mob can ask for.
pub trait MobWorld {
    /// A path, or `None` when there is none or the searches of this tick are spent.
    fn find_path(&mut self, query: &PathQuery) -> Option<FoundPath>;
    /// Whether the block is solid.
    fn solid(&self, block: BlockPos) -> bool;
    /// Whether the block holds water.
    fn water(&self, block: BlockPos) -> bool;
    /// Whether the block is part of a closed wooden door.
    fn wooden_door(&self, block: BlockPos) -> bool;
    /// Whether a mob whose feet are in the block finds grass to eat. The grass is a plant of the
    /// tag `edible_for_sheep` in it, or a grass block below it.
    fn grazeable(&self, block: BlockPos) -> bool;
}

/// What one mob keeps from tick to tick.
pub trait MobMind: Send + core::fmt::Debug {
    /// One tick of its choices.
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction;
}
