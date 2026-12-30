//! A hit that may happen, and what it is made from.

use std::sync::Arc;

use crate::kernel::combat::{ArrowShot, Source};
use crate::kernel::death::Slayer;
use crate::kernel::entities::Blaster;
use crate::kernel::store::EntityId;
use crate::model::EffectInstance;

/// What a projectile does to the player that it hits.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Projectile {
    pub attacker: Option<EntityId>,
    pub velocity: [f64; 3],
    /// The entity type of what flew, when it is not the attacker.
    pub direct: Option<&'static str>,
    /// The damage type, such as `arrow`.
    pub kind: &'static str,
    pub amount: f32,
    /// It knocks back also when it does no damage.
    pub knocks_back: bool,
    /// A push along the ground on top of the knockback.
    pub shove: Option<[f64; 2]>,
}

/// Extra knockback along a yaw.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Push {
    pub power: f64,
    pub yaw: f32,
    /// The knockback of a swing comes first, as a spear adds it to what a hit gives.
    pub thrust: bool,
}

/// The weapon of a swing, which a hit that counts wears.
#[derive(Debug, Clone)]
pub(crate) struct Swung {
    /// Where it was held at the swing: the attacker may have switched before the hit lands.
    pub hotbar: u8,
    pub item: String,
    pub wear: u32,
}

/// What a hit does besides its damage. It waits with the blow, so that a blow that is
/// cancelled, or does not count, does none of it.
#[derive(Debug, Clone, Default)]
pub(crate) struct OnHit {
    /// Given by the attacker to the target.
    pub effects: Vec<EffectInstance>,
    /// Where an instant effect comes from, which its knockback is away from.
    pub from: [f64; 3],
    /// How long the target burns.
    pub ignite: f32,
    /// Calls lightning on the target, as far as the weather allows.
    pub channels: bool,
    /// The arrow of a player that hits.
    pub arrow: Option<ArrowShot>,
    /// What a mob that attacks heals when the hit kills.
    pub heals: f32,
    /// It hits the head or the neck of an ender dragon, which takes it whole.
    pub head: bool,
}

/// One hit that may happen.
#[derive(Debug, Clone)]
pub(crate) struct Blow {
    pub target: EntityId,
    pub source: Source,
    pub amount: f32,
    pub attacker: Option<EntityId>,
    /// The attacker as it was at the hit, for the death of a player.
    pub slayer: Option<Slayer>,
    pub push: Option<Push>,
    /// A velocity along the ground that is added after the knockback.
    pub shove: Option<[f64; 2]>,
    /// A critical hit, of the magic kind when true.
    pub critical: Option<bool>,
    pub stops_sprint: bool,
    /// The swing that costs the attacker food; its sweep blows do not cost again.
    pub exhausts: bool,
    /// What the attacker swung; sweep blows and projectiles wear nothing.
    pub weapon: Option<Swung>,
    /// The blows that follow when this one counts.
    pub sweep: Vec<Blow>,
    /// Asked for by a plugin or a command, so that no enchantment of the attacker answers it.
    pub commanded: bool,
    pub on_hit: OnHit,
    /// The mob whose blast this is.
    pub blaster: Option<Arc<Blaster>>,
}

impl Blow {
    pub(crate) fn new(target: EntityId, source: Source, amount: f32) -> Self {
        Self {
            target,
            source,
            amount,
            attacker: None,
            slayer: None,
            push: None,
            shove: None,
            critical: None,
            stops_sprint: false,
            exhausts: false,
            weapon: None,
            sweep: Vec::new(),
            commanded: false,
            on_hit: OnHit::default(),
            blaster: None,
        }
    }
}
