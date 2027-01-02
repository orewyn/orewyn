//! What hits left of a vanilla mob that acts: its health, its panic, its death and what it drops,
//! as vanilla does. The hits are [`blow`].

use crate::kernel::entities::Role;

mod blow;
mod breath;
mod burst;
mod death;
mod effects;
mod exposure;
mod ink;
mod kinds;
mod landing;
mod loot;
mod shape;
mod shown;
mod strider;

pub(super) use effects::HEALTH;

pub(crate) use death::{Blaster, Dying, Fallen};
pub(crate) use shape::{mob_box, mob_size};

use crate::kernel::combat::{Exposure, MAX_AIR};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{DeedBlow, DeedEntity, Effects, MetadataValue};

/// The ticks for which a hurt animal runs, as long as vanilla remembers the damage.
const PANIC: u8 = 40;
/// The ticks for which vanilla remembers who hit a mob.
const ATTACKED: u8 = 100;
/// The ticks for which a death still counts as the player's, who last hurt the mob.
const CREDIT: u8 = 100;
/// The ticks from the death to the removal of the body.
const DEATH: u8 = 20;
/// The entity event of the smoke when the body goes.
const POOF: i8 = 60;

/// What hits left of a mob.
#[derive(Debug, Clone, Default)]
pub(crate) struct Wounds {
    /// Its health; `None` for one that was never hurt.
    pub health: Option<f32>,
    invulnerable: u32,
    last_hurt: f32,
    /// The ticks for which it still runs.
    panic: u8,
    /// The ticks for which something alive counts as having just hit it.
    attacked: u8,
    /// The ticks for which its death still gives a player experience.
    credit: u8,
    /// The player who hurt it last.
    by: Option<EntityId>,
    /// The player or mob that hit it last.
    foe: Option<EntityId>,
    /// The ticks for which a glow squid stays dark.
    dark: u8,
    /// The ticks since it died.
    dead: Option<u8>,
    /// The mob and the blow as a player's kill left them, for a plugin that tells of it.
    pub slain: Option<Box<(Box<DeedEntity>, DeedBlow)>>,
    /// Its fire, air, cold and fall.
    pub exposure: Exposure,
    /// Its status effects.
    pub effects: Effects,
    /// Its yellow hearts.
    pub absorption: f32,
}

impl Wounds {
    /// Those of a new mob of this type, which has all the air that it holds.
    pub(crate) fn of(kind: Option<&str>) -> Self {
        Self {
            exposure: Exposure::holding(kind.map_or(MAX_AIR, breath::max_air)),
            ..Self::default()
        }
    }

    pub(crate) const fn is_dying(&self) -> bool {
        self.dead.is_some()
    }

    /// Whether it is dead or has no health left while plugins still decide over its death,
    /// so that nothing put on it would drop.
    pub(crate) fn is_doomed(&self) -> bool {
        self.is_dying() || self.health.is_some_and(|h| h <= 0.0)
    }

    /// The player who hurt it, for as long as vanilla remembers them.
    pub(crate) fn hurt_by(&self) -> Option<EntityId> {
        self.by.filter(|_| self.credit > 0)
    }

    pub(crate) const fn panics(&self) -> bool {
        self.panic > 0
    }

    pub(crate) const fn was_attacked(&self) -> bool {
        self.attacked > 0
    }

    /// The player or mob that hit it, for as long as it counts as just hit.
    pub(crate) fn attacker(&self) -> Option<EntityId> {
        self.foe.filter(|_| self.attacked > 0)
    }
}

impl State {
    /// Counts the invulnerability and the panic down, and takes away the bodies of the dead.
    pub(crate) fn tick_wounds(&mut self) {
        let mut hurt = self.entities.all.with(Role::Wounded);
        hurt.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.simulates(e))
        });
        for id in hurt {
            let Some(e) = self.entities.all.get_mut(&id) else {
                continue;
            };
            let wounds = &mut e.wounds;
            wounds.invulnerable = wounds.invulnerable.saturating_sub(1);
            wounds.panic = wounds.panic.saturating_sub(1);
            wounds.attacked = wounds.attacked.saturating_sub(1);
            wounds.credit = wounds.credit.saturating_sub(1);
            wounds.dead = wounds.dead.map(|t| t.saturating_add(1));
            let gone = wounds.dead.is_some_and(|t| t >= DEATH);
            if wounds.dark > 0 {
                wounds.dark -= 1;
                let left = i32::from(wounds.dark);
                e.describe(vec![(ink::DARK, MetadataValue::Int(left))]);
            }
            if gone {
                let world = e.world().clone();
                self.tracking.status(world, id, POOF);
                self.mob_effects_go(id);
                self.split_cube(id);
                self.remove_entity(id);
            }
        }
    }
}
