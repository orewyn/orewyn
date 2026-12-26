//! What a native mob sees of its world and answers in one tick, and who makes its mind
//! ([ADR 0670](https://github.com/orewyn/orewyn/blob/main/docs/adr/0670-the-vanilla-mobs-are-a-native-module.md)).
//! The instance implements [`MobWorld`]; the mobs implement the two other traits.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::{DoorStrike, MobAnswer, MobBatch, Monster};

use super::Fuse;
use crate::world::paths::{FoundPath, PathQuery};
use crate::world::physics::Drive;

/// A player that mobs may notice: no spectator and not dead.
#[derive(Debug, Clone, PartialEq)]
pub struct MobPlayer {
    /// Tells the players apart.
    pub id: u128,
    /// Where its feet are.
    pub feet: [f64; 3],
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
    pub feet: [f64; 3],
    /// It is a baby.
    pub baby: bool,
    /// It is in love.
    pub in_love: bool,
}

/// The entrance of a hive with room for a bee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobHive {
    /// The hive or nest.
    pub hive: [i32; 3],
    /// The block before its entrance.
    pub door: [i32; 3],
}

/// What a look around found for a mob that forages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MobSurroundings {
    /// The nearest flower.
    pub flower: Option<[i32; 3]>,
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
    pub feet: [f64; 3],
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
    pub leash: Option<[f64; 3]>,
    /// It was hurt a moment ago.
    pub hurt: bool,
    /// Something alive hit it in the last seconds.
    pub attacked: bool,
    /// It is rolled up, or about to be, as what clients see says.
    pub curled: bool,
    /// The feet of the undead mobs of its world, for one that rolls up.
    pub undead: &'a [[f64; 3]],
    /// It was told to sit.
    pub sitting: bool,
    /// The feet of its owner, when they are in its world and no spectator.
    pub owner: Option<[f64; 3]>,
    /// The feet of the player who hurt it a moment ago.
    pub threat: Option<[f64; 3]>,
    /// The feet of whom it is angry at.
    pub target: Option<[f64; 3]>,
    /// It sees whom it goes for now.
    pub sees_target: bool,
    /// Something lit its fuse for good, for a mob that explodes.
    pub ignited: bool,
    /// The feet of the mobs of its world that it runs from.
    pub feared: &'a [[f64; 3]],
    /// For a mob that lives in a hive.
    pub forage: Option<MobForage>,
    /// It breaks wooden doors now: one that can, in a hard world.
    pub breaks_doors: bool,
}

/// The blocks and paths that a mob may ask for.
pub trait MobWorld {
    /// A path, or `None` when there is none or the searches of this tick are spent.
    fn find_path(&mut self, query: &PathQuery) -> Option<FoundPath>;
    /// Whether the block is solid.
    fn solid(&self, block: [i32; 3]) -> bool;
    /// Whether the block holds water.
    fn water(&self, block: [i32; 3]) -> bool;
    /// Whether the block is part of a closed wooden door.
    fn wooden_door(&self, block: [i32; 3]) -> bool;
    /// Whether a mob whose feet are in the block finds grass to eat: a plant of the tag
    /// `edible_for_sheep` in it, or a grass block below it.
    fn grazeable(&self, block: [i32; 3]) -> bool;
}

/// A step of a mob that eats grass, as `EatBlockGoal` of 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graze {
    /// It lowers its head.
    Starts,
    /// It takes the bite.
    Bites,
}

/// A step of a squid's stroke, as `Squid.aiStep` of 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Jet {
    /// Its tentacles start a new stroke, which its clients must hear of.
    Starts,
    /// It pushes off with this velocity.
    Push([f64; 3]),
    /// It glides and slows down.
    Glide,
}

/// A change of a mob that rolls up, as the states of `Armadillo` of 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curl {
    /// It starts to roll up.
    Rolls,
    /// It is rolled up.
    Hides,
    /// It puts its head out for a moment.
    Peeks,
    /// It starts to unroll.
    Unrolls,
    /// It stands again.
    Stands,
}

/// How a mob moves and looks until its next tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MobAction {
    /// Where the body faces, in degrees.
    pub yaw: f32,
    /// The yaw and pitch of the head, in degrees.
    pub head: [f32; 2],
    /// The inputs that move it.
    pub drive: Drive,
    /// The peer that it has a baby with now.
    pub mate: Option<u128>,
    /// It lays an egg now.
    pub lays: bool,
    /// It hops now, with this jump strength.
    pub hop: Option<f32>,
    /// Where it jumps to at once, instead of walking there.
    pub teleport: Option<[f64; 3]>,
    /// It bites whom it is angry at now.
    pub bites: bool,
    /// The hive that it goes into now.
    pub enter: Option<[i32; 3]>,
    /// It gathered nectar now.
    pub gathered: bool,
    /// The step of eating grass that it takes in this tick.
    pub graze: Option<Graze>,
    /// What it does to a door in this tick.
    pub door: Option<DoorStrike>,
    /// The step of its stroke, for a mob that moves by jets.
    pub jet: Option<Jet>,
    /// What it does with its shell now.
    pub curl: Option<Curl>,
    /// What its fuse does now.
    pub fuse: Option<Fuse>,
}

/// What one mob keeps from tick to tick.
pub trait MobMind: Send + core::fmt::Debug {
    /// One tick of its choices.
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction;
}

/// Mobs whose minds are elsewhere and choose all at once, as a plugin's do.
pub trait RemoteMobs: Send + Sync {
    /// What the mobs of `batch`, which are in `world`, do. A mob without an answer stands
    /// still.
    fn think(&self, world: &str, batch: &MobBatch) -> Vec<MobAnswer>;
}

/// The mobs of a world: what they are and what they do.
pub trait NativeMobs: Send + Sync + core::fmt::Debug {
    /// The minds, when they are not those of [`NativeMobs::mind`].
    fn remote(&self) -> Option<&dyn RemoteMobs> {
        None
    }
    /// Whether the mobs of a type act.
    fn runs(&self, kind: &str) -> bool {
        self.mind(kind, 0).is_some()
    }
    /// The mind of a new mob of a type, without `minecraft:`; `None` for a type that does
    /// not act, or that the config turns off.
    fn mind(&self, kind: &str, seed: u64) -> Option<Box<dyn MobMind>>;
    /// Whether the item is food that a mob of the type breeds and grows by.
    fn eats(&self, kind: &str, item: &str) -> bool;
    /// The `max_health` of a mob of the type, which some have more of when tamed; `None`
    /// for one that cannot be hurt.
    fn health(&self, kind: &str, tamed: bool) -> Option<f32>;
    /// The `attack_damage` of a mob that turns on whoever hurts it; `None` for one that
    /// does not.
    fn bite(&self, kind: &str) -> Option<f32>;
    /// What a mob of the type has as a monster; `None` for one that is none.
    fn monster(&self, kind: &str) -> Option<Monster>;
    /// The item that tames a mob of the type; `None` for one that cannot be tamed.
    fn tamed_by(&self, kind: &str) -> Option<&str>;
    /// Whether a player can lead a mob of the type on a leash.
    fn leashes(&self, kind: &str) -> bool;
    /// Whether a mob of the type explodes beside its target, and so wants to know whether
    /// it sees it.
    fn swells(&self, kind: &str) -> bool;
    /// The blocks that a mob of the type gathers nectar from; `None` for one that lives in
    /// no hive.
    fn forages(&self, kind: &str) -> Option<Vec<String>>;
}
