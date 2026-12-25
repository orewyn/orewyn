//! What the vanilla mobs share, one module each. A mob is an [`Animal`]: the numbers and the
//! food that differ. Nothing here names a mob.

mod anger;
mod breed;
mod follow_owner;
mod follow_parent;
mod graze;
mod ground;
mod head;
mod home;
mod hover;
mod lay;
mod leash;
mod look;
mod mind;
mod panic;
mod pollinate;
mod sit;
mod stroll;
mod tempt;
#[cfg(test)]
mod tests;
mod way;

pub use mind::Mind;

use orewyn_shared::world::mobs::{Graze, MobHive, MobPeer, MobPlayer};
use orewyn_shared::world::ticks::TickRandom;

/// What differs between the animals.
#[derive(Debug, Clone, Copy)]
pub struct Animal {
    /// The `max_health` attribute; `None` for one that cannot be hurt.
    pub health: Option<f32>,
    /// What a mob that turns on whoever hurts it does then.
    pub fights: Option<Fights>,
    /// The `flying_speed` attribute of a mob that flies. Such a mob hovers about, and
    /// has no goals of panic, strolling or looking, as `Bee` has none.
    pub flight: Option<f32>,
    /// The speed modifier of running away when hurt.
    pub panic: f32,
    /// The `movement_speed` attribute.
    pub speed: f32,
    /// The speed modifier of a stroll.
    pub stroll: f32,
    /// The speed modifier of following food.
    pub tempt: f32,
    /// The items that it follows.
    pub food: &'static [&'static str],
    /// The speed modifier of a baby that follows a grown one.
    pub follow_parent: f32,
    /// The items that it breeds and grows by.
    pub feeds: &'static [&'static str],
    /// The item that tames it.
    pub tamed_by: Option<&'static str>,
    /// It gathers nectar from the items of `food` and lives in a hive.
    pub hive: bool,
    /// Whether it eats grass.
    pub grazes: bool,
    /// Whether a grown one lays an egg from time to time.
    pub lays: bool,
}

/// The numbers of a mob that turns on whoever hurts it.
#[derive(Debug, Clone, Copy)]
pub struct Fights {
    /// The `attack_damage` attribute.
    pub damage: f32,
    /// The `max_health` of a tamed one.
    pub tamed_health: f32,
}

/// Where a goal wants the mob to walk.
#[derive(Debug, Clone, PartialEq)]
enum Wanted {
    /// The first of these blocks that it can stand on, near its own.
    Stroll(Vec<[i32; 3]>, f32),
    /// Somewhere in the air above the ground under the first of these blocks that has
    /// ground under it, else the first that is air; with how far above the ground.
    Hover(Vec<([i32; 3], i32)>),
    /// The feet of someone.
    Follow([f64; 3], f32),
    /// Nowhere: stop.
    Stay,
    /// At once to the first of these blocks that it can stand on.
    Teleport(Vec<[i32; 3]>),
}

/// What the goals of one mob see and ask for.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
struct Body {
    feet: [f64; 3],
    eye_y: f64,
    /// The players near it in this tick.
    players: Vec<MobPlayer>,
    random: TickRandom,
    /// Whether it still walks a path.
    walking: bool,
    wanted: Option<Wanted>,
    /// What it looks at.
    look: Option<[f64; 3]>,
    baby: bool,
    in_love: bool,
    /// It was hurt a moment ago.
    hurt: bool,
    /// The others of its kind near it, when it is in love or a baby.
    peers: Vec<MobPeer>,
    /// The peer that it has a baby with in this tick.
    mate: Option<u128>,
    /// It was told to sit.
    sitting: bool,
    /// The feet of its owner, when it can follow them.
    owner: Option<[f64; 3]>,
    /// The feet of whom it is angry at.
    target: Option<[f64; 3]>,
    /// It runs after its target and bites what it reaches.
    attacking: bool,
    /// There is grass to eat where it stands.
    grazeable: bool,
    /// The step of eating that it takes in this tick.
    graze: Option<Graze>,
    /// What it knows of flowers and hives, when it lives in one.
    hive: HiveLife,
}

/// What a mob that lives in a hive remembers between its looks around.
#[derive(Debug, Default)]
struct HiveLife {
    nectar: bool,
    /// It is night or it rains.
    homeward: bool,
    flower: Option<[i32; 3]>,
    home: Option<MobHive>,
    /// The ticks since it last had nectar.
    without_nectar: u32,
    /// The hive that it goes into in this tick.
    enter: Option<[i32; 3]>,
    /// It gathered nectar in this tick.
    gathered: bool,
}

impl Body {
    /// The square of the distance from its feet to `to`.
    fn distance_sq(&self, to: [f64; 3]) -> f64 {
        let from = self.feet;
        (0..3).map(|i| (to[i] - from[i]) * (to[i] - from[i])).sum()
    }

    /// The nearest player within `range` blocks that `wanted` accepts.
    fn nearest(&self, range: f64, wanted: impl Fn(&MobPlayer) -> bool) -> Option<&MobPlayer> {
        self.players
            .iter()
            .filter(|p| self.distance_sq(p.feet) <= range * range && wanted(p))
            .min_by(|a, b| {
                self.distance_sq(a.feet)
                    .total_cmp(&self.distance_sq(b.feet))
            })
    }

    /// The nearest peer that `wanted` accepts.
    fn nearest_peer(&self, wanted: impl Fn(&MobPeer) -> bool) -> Option<&MobPeer> {
        self.peers.iter().filter(|p| wanted(p)).min_by(|a, b| {
            self.distance_sq(a.feet)
                .total_cmp(&self.distance_sq(b.feet))
        })
    }

    fn peer(&self, id: u128) -> Option<&MobPeer> {
        self.peers.iter().find(|p| p.id == id)
    }

    fn player(&self, id: u128) -> Option<&MobPlayer> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Whether an event of the chance of 1 in `one_in` happens.
    fn chance(&mut self, one_in: u32) -> bool {
        self.random.next_below(one_in) == 0
    }
}
