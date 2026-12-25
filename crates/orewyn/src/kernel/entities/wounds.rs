//! What hits left of a vanilla mob that acts: its health, its panic, its death and what it
//! drops, as `LivingEntity.die` of 26.4.1. The hits are [`blow`].

use crate::kernel::entities::Role;
use crate::kernel::item_flow::Cause;
use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

mod blow;
mod effects;
mod exposure;
mod ink;
mod loot;

pub(crate) use blow::mob_size;
pub(crate) use effects::undead;

use crate::kernel::combat::Exposure;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, Effects, MetadataValue};

/// The ticks for which a hurt animal runs, as long as vanilla remembers the damage.
const PANIC: u8 = 40;
/// The ticks for which vanilla remembers who hit a mob.
const ATTACKED: u8 = 100;
/// The ticks for which a death still counts as the player's, who last hurt the mob.
const CREDIT: u8 = 100;
/// The ticks from the death to the removal of the body.
const DEATH: u8 = 20;
/// The entity events of a death, and of the smoke when the body goes.
const DIES: i8 = 3;
const POOF: i8 = 60;
const SALT: u64 = 0x0064_6965;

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
    /// The ticks for which a glow squid stays dark.
    dark: u8,
    /// The ticks since it died.
    dead: Option<u8>,
    /// Its fire, air, cold and fall.
    pub exposure: Exposure,
    /// Its status effects.
    pub effects: Effects,
    /// Its yellow hearts.
    pub absorption: f32,
}

impl Wounds {
    pub(crate) const fn is_dying(&self) -> bool {
        self.dead.is_some()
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
}

impl State {
    /// The death of a mob: its animation starts, its lead and what it drops come off.
    fn kill_mob(&mut self, id: EntityId, killer: Option<EntityId>) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if let Some(body) = &mut e.living {
            // No inputs, but a flier or a swimmer stays held up as before.
            body.drive = body.drive.map(|d| Drive {
                flight: d.flight,
                ..Drive::default()
            });
        }
        let (world, position, baby) = (e.world.clone(), e.position, e.life.is_baby());
        let riders = e.riders.clone();
        let kind = e.kind.info().map(|i| format!("minecraft:{}", i.name));
        let monster = self.monster_of(id);
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let credited = e.wounds.credit > 0;
        self.tracking.status(world.clone(), id, DIES);
        if let Some((killer, kind)) = killer.zip(kind) {
            self.deed(killer, || Deed::Killed(kind));
        }
        self.release(id);
        // A body is not saved, so nothing may stay on it.
        for rider in riders {
            self.entities.get_off(rider);
        }
        if !self.rules_of(&world).bool(MOB_DROPS) {
            return;
        }
        self.drop_gear(id, killer, credited, baby);
        // Baby animals leave nothing else.
        if baby && monster.is_none() {
            return;
        }
        for stack in self.mob_loot(&world, id, killer) {
            self.making(Cause::Loot, |st| st.drop_from_mob(&world, position, stack));
        }
        if credited {
            let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
            let experience = monster.map_or_else(
                || 1 + random.next_below(3),
                |m| m.experience[usize::from(baby)],
            );
            self.award_experience(&world, position, experience);
        }
    }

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
                let world = e.world.clone();
                self.tracking.status(world, id, POOF);
                self.remove_entity(id);
            }
        }
    }
}
