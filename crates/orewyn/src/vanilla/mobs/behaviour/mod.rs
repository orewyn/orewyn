//! What the vanilla mobs share, one module each. A mob is an [`Animal`]: the numbers and the
//! food that differ. Nothing here names a mob.

mod anger;
mod body;
mod breach;
mod breed;
mod cube;
mod curl;
mod fish;
mod flee;
mod follow_owner;
mod follow_parent;
mod goal_set;
mod graze;
mod ground;
mod head;
mod home;
mod hop;
mod hover;
mod lay;
mod leash;
mod look;
mod mind;
mod panic;
mod pollinate;
mod sit;
mod squid;
mod stroll;
mod swell;
mod tempt;
#[cfg(test)]
mod tests;
mod way;

pub use cube::CubeMind;
pub use fish::FishMind;
pub use mind::Mind;
pub use squid::SquidMind;

use body::Body;
use orewyn_shared::world::mobs::Monster;

/// The block that a position is in, as the array that [`orewyn_shared::world::mobs::MobWorld`]
/// takes.
fn block_of(position: [f64; 3]) -> [i32; 3] {
    orewyn_shared::ai::block_of(position).into()
}

/// What differs between the animals.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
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
    /// Whether a grown one lays an egg, or sheds what its kind sheds, from time to time.
    pub lays: bool,
    /// Whether it rolls up when it is scared, and panics only at its surroundings.
    pub curls: bool,
    /// What a rabbit does that the others do not.
    pub hare: Option<Hare>,
    /// What a mob does that goes for players on its own.
    pub hostile: Option<Hostile>,
}

impl Animal {
    /// A grown animal with nothing of its own, which each mob changes.
    pub(super) const PLAIN: Self = Self {
        health: None,
        fights: None,
        flight: None,
        panic: 1.0,
        speed: 0.0,
        stroll: 1.0,
        tempt: 1.0,
        food: &[],
        follow_parent: 1.0,
        feeds: &[],
        tamed_by: None,
        hive: false,
        grazes: false,
        lays: false,
        curls: false,
        hare: None,
        hostile: None,
    };
}

/// A creeper goes for players, swells beside them and runs from cats.
#[derive(Debug, Clone, Copy)]
pub struct Hostile {
    /// What the kernel needs to know of it.
    pub monster: Monster,
    /// The speed modifier of running from a cat or an ocelot.
    pub flee: f32,
}

/// A rabbit hops, runs from players and follows no grown one.
#[derive(Debug, Clone, Copy)]
pub struct Hare {
    /// The speed modifier of running from a player.
    pub flee: f32,
    /// The speed modifier of walking to a mate.
    pub breed: f32,
    /// The blocks within which a player draws its eyes.
    pub look: f64,
}

/// What differs between the monsters.
#[derive(Debug, Clone, Copy)]
pub struct Hunter {
    /// The `max_health` attribute.
    pub health: f32,
    /// The `attack_damage` attribute.
    pub damage: f32,
    /// The `movement_speed` attribute.
    pub speed: f32,
    /// How much faster a baby is.
    pub baby_speed: f32,
    /// What the kernel needs to know of it.
    pub monster: Monster,
}

/// The numbers of a mob that turns on whoever hurts it.
#[derive(Debug, Clone, Copy)]
pub struct Fights {
    /// The `attack_damage` attribute.
    pub damage: f32,
    /// The `max_health` of a tamed one.
    pub tamed_health: f32,
}

/// How close to its flower or its hive a bee leaves its path and flies straight, as vanilla
/// does: a path may end a block short of where it must be.
const CLOSE: f64 = 1.8;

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
    /// In a straight line through the air to a place at most [`CLOSE`] away, with no path.
    Straight([f64; 3], f32),
    /// Nowhere: stop.
    Stay,
    /// At once to the first of these blocks that it can stand on.
    Teleport(Vec<[i32; 3]>),
}
