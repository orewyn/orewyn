//! The death of a mob and what plugins decide about it (`orewyn:world/entity-death`).

use std::sync::Arc;

use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::effects::show;
use crate::kernel::blocks::asked::decided_experience;
use crate::kernel::combat::Source;
use crate::kernel::death::Saving;
use crate::kernel::entities::{Cube, event_entity};
use crate::kernel::entity_acts::totals;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, MobDeathCall};
use crate::kernel::item_flow::Cause;
use crate::kernel::plugin_input::EventEntity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::ItemStack;

/// The event of a mob that has no health left.
pub(super) const MOB_DEATH: &str = "orewyn:world/entity-death";
/// The entity event of a death.
const DIES: i8 = 3;
const SALT: u64 = 0x0064_6965;

/// What a mob leaves behind.
#[derive(Debug, Default)]
struct Spoils {
    drops: Vec<ItemStack>,
    /// The slots whose gear is among the drops.
    gear: Vec<EquipmentSlot>,
    experience: u32,
}

/// A mob that exploded, as it was then: it is gone when the deaths of its blast are raised.
#[derive(Debug)]
pub(crate) struct Blaster {
    pub mob: EventEntity,
    pub charged: bool,
}

/// A death that plugins watch and that is not raised yet.
#[derive(Debug)]
pub(crate) struct Dying {
    pub id: EntityId,
    pub killer: Option<EntityId>,
    pub last: Source,
    /// Set when the blast of a mob killed it.
    pub blaster: Option<Arc<Blaster>>,
}

/// A death that waits for the plugins.
#[derive(Debug)]
pub(crate) struct Fallen {
    pub(crate) id: EntityId,
    killer: Option<EntityId>,
    last: Source,
    spoils: Spoils,
}

impl State {
    /// What the mob leaves when it dies now.
    fn spoils(&mut self, id: EntityId, killer: Option<EntityId>, last: Source) -> Spoils {
        let mut spoils = Spoils::default();
        let Some(e) = self.entities.all.get(&id) else {
            return spoils;
        };
        // As vanilla, a mannequin leaves no gear, loot or experience: it is no mob.
        if e.is_mannequin() {
            return spoils;
        }
        let (world, baby) = (e.world().clone(), e.life.is_baby());
        let credited = e.wounds.credit > 0;
        if !self.rules_of(&world).bool(MOB_DROPS) {
            return spoils;
        }
        for (slot, stack) in self.gear_drops(id, killer, credited, baby) {
            spoils.gear.push(slot);
            spoils.drops.push(stack);
        }
        spoils.drops.extend(self.chest_spoils(id));
        let monster = self.monster_of(id);
        // Baby animals leave nothing else.
        if baby && monster.is_none() {
            return spoils;
        }
        spoils.drops.extend(self.mob_loot(&world, id, killer, last));
        let cube = self.entities.all.get(&id).and_then(Cube::of);
        if let Some(cube) = cube.filter(|_| credited) {
            spoils.experience = u32::from(cube.size);
        } else if credited {
            let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
            spoils.experience = monster.map_or_else(
                || 1 + random.next_below(3),
                |m| m.experience[usize::from(baby)],
            );
        }
        spoils
    }

    /// The death of a mob that no plugin watches.
    pub(super) fn kill_mob(&mut self, id: EntityId, killer: Option<EntityId>, last: Source) {
        let spoils = self.spoils(id, killer, last);
        self.end_mob(id, killer, last, spoils);
    }

    /// The animation of a death starts, the lead comes off and the spoils drop.
    fn end_mob(&mut self, id: EntityId, killer: Option<EntityId>, last: Source, spoils: Spoils) {
        self.mourn(id, last.kind, killer);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        e.wounds.dead = Some(0);
        if let Some(body) = &mut e.living {
            // No inputs, but a flier or a swimmer stays held up as before.
            body.drive = body.drive.map(|d| Drive {
                flight: d.flight,
                ..Drive::default()
            });
        }
        let (world, position) = (e.world().clone(), e.position);
        let riders = e.riders.clone();
        self.tracking.status(world.clone(), id, DIES);
        if let Some(killer) = killer
            && let Some(victim) = self.deed_entity(id)
        {
            self.remember_kill(id, killer, &victim, last);
            self.kill_deeds(killer, victim, last);
        }
        self.release(id);
        self.free_points(id);
        // A body is not saved, so nothing may stay on it.
        for rider in riders {
            self.entities.get_off(rider);
        }
        for slot in spoils.gear {
            self.set_gear(id, slot, None);
        }
        for stack in spoils.drops {
            self.making(Cause::Loot, |st| st.drop_from_mob(&world, position, stack));
        }
        self.award_experience(&world, position, spoils.experience);
    }

    /// The events of the deaths of mobs of the last tick.
    pub(crate) fn mob_death_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.melee.dying)
            .into_iter()
            .filter_map(|dying| {
                let Dying {
                    id,
                    killer,
                    last,
                    blaster,
                } = dying;
                let e = self.entities.all.get(&id)?;
                let world = e.world().clone();
                let data = self.player_settings.combat.as_ref();
                let damage = data.and_then(|d| d.damage_type(last.kind));
                let named = damage.map_or_else(String::new, |t| format!("minecraft:{}", t.name));
                let spoils = self.spoils(id, killer, last);
                let doomed = self.doomed(id, last.kind);
                let e = self.entities.all.get(&id)?;
                let entity = event_entity(e)?;
                let seq = self.melee.numbered.take();
                let by_mob = killer.and_then(|k| self.entities.all.get(&k));
                let blown = blaster.as_ref().map(|b| b.mob.clone());
                let call = MobDeathCall {
                    entity,
                    killer_mob: blown.or_else(|| by_mob.and_then(event_entity)),
                    killer_charged: blaster.is_some_and(|b| b.charged),
                    killer: killer
                        .filter(|k| self.members.contains_key(k))
                        .map(|k| self.handles.ensure(k)),
                    kind: named,
                    drops: totals(&spoils.drops),
                    experience: spoils.experience,
                    seq,
                    doomed,
                };
                let fallen = Fallen {
                    id,
                    killer,
                    last,
                    spoils,
                };
                self.melee.fallen.insert(seq, fallen);
                Some(New {
                    event: MOB_DEATH.into(),
                    world: self.world_names.share(&world),
                    body: Body::MobDeath(call),
                    reply: None,
                })
            })
            .collect()
    }

    /// The mob dies and leaves what the plugins settled on.
    pub(crate) fn apply_mob_death(&mut self, call: &MobDeathCall, res: &Resolution) -> Applied {
        let Some(fallen) = self.melee.fallen.remove(&call.seq) else {
            return Applied::Refused("the mob is gone".to_owned());
        };
        let spoils = Spoils {
            drops: self.decided_drops(&fallen.spoils.drops, res, "drops"),
            experience: decided_experience(fallen.spoils.experience, res),
            gear: fallen.spoils.gear,
        };
        self.end_mob(fallen.id, fallen.killer, fallen.last, spoils);
        Applied::Ok(Vec::new())
    }

    /// A cancelled death leaves the mob alive, with full health unless a plugin set one.
    pub(crate) fn cancel_mob_death(&mut self, call: &MobDeathCall, res: &Resolution) {
        let Some(fallen) = self.melee.fallen.remove(&call.seq) else {
            return;
        };
        let saving = Saving::of(res);
        if let Some(e) = self.entities.all.get_mut(&fallen.id) {
            e.wounds.health = None;
        }
        if let Some(mut mob) = self.mob_at(fallen.id)
            && let Some(e) = self.entities.all.get_mut(&fallen.id)
        {
            if let Some(health) = saving.health {
                let health = health.min(mob.living.max_health());
                (mob.living.health, e.wounds.health) = (health, Some(health));
            }
            show(e, &mob.living);
        }
        if let Some(item) = saving.totem {
            self.show_totem(fallen.id, &item);
        }
    }
}
