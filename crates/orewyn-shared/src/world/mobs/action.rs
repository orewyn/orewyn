//! What the mind of a mob answers in one tick.

use alloc::string::String;
use alloc::vec::Vec;

use super::{
    ClickAnswer, Curl, DoorStrike, Fuse, Graze, Jet, MAX_TYPE_ITEMS, MobAttack, MobAttributes,
    MobGesture, MobLooks, MobTarget, ThrowBack,
};
use crate::world::physics::Drive;
use crate::world::{BlockPos, Rotation, Vec3};

/// How a mob moves and looks until its next tick.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub struct MobAction {
    /// Where the body faces, in degrees.
    pub yaw: f32,
    /// The yaw and pitch of the head, in degrees.
    pub head: Rotation,
    /// The inputs that move it.
    pub drive: Drive,
    /// The mob that it has a baby with now: a peer, or one of [`MobSenses::near`].
    ///
    /// [`MobSenses::near`]: super::MobSenses::near
    pub mate: Option<u128>,
    /// The type of that baby, such as `mule`, with or without `minecraft:`. `None` is the
    /// parents' own type, so a mate of another type needs a `Some`. Only a plugin's mind sets
    /// it.
    pub baby: Option<String>,
    /// It lays an egg now.
    pub lays: bool,
    /// It hops now, with this jump strength.
    pub hop: Option<f32>,
    /// Where it jumps to at once, instead of walking there.
    pub teleport: Option<Vec3>,
    /// Whom it goes for from now on. Only a plugin's mind sets it.
    pub target: MobTarget,
    /// How it attacks now.
    pub attack: Option<MobAttack>,
    /// The hive that it goes into now.
    pub enter: Option<BlockPos>,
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
    /// What changes of how it looks. Only a plugin's mind sets it.
    pub looks: MobLooks,
    /// The type that it turns into now, in place, such as `drowned`, with or without
    /// `minecraft:`. Its name, gear, age, vehicle and riders stay, and so does whether it can
    /// despawn. Its own type and a name that is not a mob change nothing. Only a plugin's mind
    /// sets it, as the one below.
    pub becomes: Option<String>,
    /// It throws off the players who ride it. Only a plugin's mind sets it.
    pub throws: bool,
    /// The rider who steers has tamed it: it belongs to them from now on. Nothing for a mob
    /// without a rider or with an owner. Only a plugin's mind sets it, as the one below.
    pub tames: bool,
    /// The values that it has of its own from now on, which are saved with it.
    pub attributes: Option<MobAttributes>,
    /// The loose item that it takes into its empty main hand, by the ID of a [`MobItem`].
    /// Only a plugin's mind sets it, as the two below.
    pub take: Option<u128>,
    /// It throws what its main hand holds towards this point. It does so before it takes.
    pub throw_item: Option<Vec3>,
    /// It uses up one of what its main hand holds, as when it eats it. It does so after it
    /// throws and before it takes. What using the item does, such as healing, is the mind's
    /// to do. Only a plugin's mind sets it.
    pub consumes: bool,
    /// It keeps what its main hand holds, as what it took: the stack drops for certain when
    /// it dies, and it no longer despawns. For an item that a plugin put there. It counts
    /// after `take`.
    pub keep: bool,
    /// What the click of [`MobSenses::clicked`] does.
    pub answer: Option<ClickAnswer>,
    /// The items that this mob looks for from now on, in place of the
    /// [`wants`](super::MobType::wants) of its type, as `namespace:name`: at most
    /// [`MAX_TYPE_ITEMS`]. An empty list is none. `None` changes nothing. They are not saved.
    /// Only a plugin's mind sets it, as the one below.
    pub wants: Option<Vec<String>>,
    /// The projectiles that the mob turns away from now on, by their entity types, such as
    /// `arrow`, with or without `minecraft:`. One bounces off or ends on the mob and does no
    /// harm. An empty list is none. `None` changes nothing.
    ///
    /// A list with a name that is no projectile, or with more than [`MAX_TYPE_ITEMS`]
    /// names, is refused. It is not saved. Only a plugin's mind sets it.
    pub turns_away: Option<Vec<String>>,
    /// The projectiles that the mob throws back from now on, also one that it turns away.
    /// An empty list is none. `None` changes nothing.
    ///
    /// The core refuses it as it does [`turns_away`](Self::turns_away), and for a sound over
    /// 256 bytes. It is not saved. Only a plugin's mind sets it.
    pub throws_back: Option<ThrowBack>,
    /// It makes another mob of its type where it stands, without a second parent. The
    /// type needs a [`breeding`](super::MobRules::breeding) rule, whose `rest` both then
    /// take: a baby or a resting mob makes none.
    pub duplicate: bool,
    /// A vanilla level event that plays at the block of the mob now, with no data. Clients
    /// know the sound or particles by number, such as 1025 for a bat that takes off. Only a
    /// plugin's mind sets it.
    pub level_event: Option<i32>,
    /// What its clients play once now, such as the swing of an attack. Set it in the tick
    /// of the event only. Only a plugin's mind sets it.
    pub gesture: Option<MobGesture>,
    /// Whom the beam of a guardian or the tongue of a frog reaches from now on: a player or a
    /// mob by ID. An elder guardian has a beam too. Clients draw it there. It does not hurt,
    /// and it is not saved. Nothing for another type. Only a plugin's mind sets it.
    pub aims: MobTarget,
    /// Whom the heads of the Wither look at from now on: the middle one, the one on its
    /// right and the one on its left. A head with no target looks ahead. They only look, and
    /// they are not saved. Nothing for another type. Only a plugin's mind sets it.
    pub heads: [MobTarget; 3],
}

impl MobAction {
    /// One that stands, faces `yaw` and does nothing else.
    #[must_use]
    pub fn facing(yaw: f32) -> Self {
        Self {
            yaw,
            head: [yaw, 0.0].into(),
            drive: Drive::default(),
            mate: None,
            baby: None,
            lays: false,
            hop: None,
            teleport: None,
            target: MobTarget::Keep,
            attack: None,
            enter: None,
            gathered: false,
            graze: None,
            door: None,
            jet: None,
            curl: None,
            fuse: None,
            looks: MobLooks::default(),
            take: None,
            throw_item: None,
            consumes: false,
            keep: false,
            answer: None,
            wants: None,
            turns_away: None,
            throws_back: None,
            duplicate: false,
            becomes: None,
            throws: false,
            tames: false,
            attributes: None,
            level_event: None,
            gesture: None,
            aims: MobTarget::Keep,
            heads: [MobTarget::Keep; 3],
        }
    }
}

/// Whether the core takes a list of item names: at most [`MAX_TYPE_ITEMS`], none empty or
/// over 256 bytes.
#[must_use]
pub fn are_item_names(list: &[String]) -> bool {
    list.len() <= MAX_TYPE_ITEMS && list.iter().all(|n| !n.is_empty() && n.len() <= 256)
}
