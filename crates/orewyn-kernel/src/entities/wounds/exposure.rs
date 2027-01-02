//! What the surroundings do to a mob that can be hurt: fire, water, the blocks around it and
//! long falls, by the rules for players
//! ([ADR-0493](../../../../../docs/adr/ADR-0493-mobs-share-the-exposure-of-players.md)). The
//! world border hurts only players, as vanilla does.
//!
//! Powder snow puts a burning mob out and stays: a plugin that claims it is told, and melts
//! it ([ADR-3681](../../../../../docs/adr/ADR-3681-plugins-melt-powder-snow.md)).
//!
//! `ponytail:` a burning mob does not look for water. Upgrade path: the panic goal of 26.4.1.

use crate::kernel::entities::Role;
use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::physics::Aloft;

use super::{
    kinds::fire_immune,
    mob_size,
    shown::{show_exposure, show_swimming},
    strider,
};
use crate::kernel::combat::{CombatData, Source, Surroundings};
use crate::kernel::entities::living_eyes;
use crate::kernel::entities::walkers::breathes_anywhere;
use crate::kernel::environment::surroundings::Cells;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Effect;

/// The ticks before fire catches on an entity that is no player, as in vanilla.
const FIRE_IMMUNE: i32 = -1;

impl State {
    /// One tick of what the surroundings do to each mob that a player keeps active.
    /// `ponytail:` on the tick thread: reading the blocks is a small part of the step, and
    /// sharing it gave no speedup. Upgrade path: split what is applied from what is read.
    pub(crate) fn expose_mobs(&mut self) {
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let mut ids = self.entities.all.with(Role::Living);
        ids.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.simulates(e))
        });
        for id in ids {
            self.expose_mob(&data, id);
        }
    }

    /// The blocks, feet and size of a mob that can be hurt; `mob_box` is for any mob.
    fn mob_body(&self, id: EntityId) -> Option<(Cells<'_>, [f64; 3], [f64; 3])> {
        self.mob_at(id).and_then(|_| self.mob_box(id))
    }

    fn mob_box(&self, id: EntityId) -> Option<(Cells<'_>, [f64; 3], [f64; 3])> {
        let e = self.entities.all.get(&id)?;
        let (width, height) = mob_size(e)?;
        let eyes = f64::from(living_eyes(e)?);
        let chunks = self.chunks.get(e.world())?;
        let registry = chunks.registry()?;
        let cells = Cells::new(chunks, registry);
        Some((cells, e.position, [width, height, e.position[1] + eyes]))
    }

    fn around_mob(&self, id: EntityId) -> Option<Surroundings> {
        let (cells, feet, size) = self.mob_body(id)?;
        let [width, height, _] = size;
        let mut at = cells.around(feet, width, height);
        cells.above(&mut at, feet, size);
        let e = self.entities.all.get(&id)?;
        // What flies through blocks, as a vex and a dragon do, is smothered by none.
        let body = e.living.as_deref();
        at.suffocating &= !body.is_some_and(|m| matches!(m.aloft, Aloft::Ghosts { .. }));
        at.magma = e.on_ground && e.vehicle.is_none() && cells.magma_under(feet);
        Some(at)
    }

    /// Tells who claims the powder snow that put a burning mob out.
    fn doused_mob(&mut self, id: EntityId) {
        let Some((cells, feet, [width, height, _])) = self.mob_box(id) else {
            return;
        };
        let snow = cells.powder_snow(feet, width, height);
        let griefs = cells.chunks.game_rules().bool(MOB_GRIEFING);
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        for pos in snow {
            self.doused(&world, pos, id, griefs);
        }
    }

    fn expose_mob(&mut self, data: &CombatData, id: EntityId) {
        let Some(mut at) = self.around_mob(id) else {
            return;
        };
        self.out_of_water(id, &mut at);
        let gills = self.never_drowns(id, at.water);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        // Vanilla forgets the fall of a rider.
        if e.vehicle.is_some() {
            e.wounds.exposure.fallen = 0.0;
        }
        let has = |effect| e.wounds.effects.get(effect).is_some();
        at.water_breathing |= has(Effect::WaterBreathing) || has(Effect::ConduitPower);
        at.water_breathing |= gills;
        at.water_breathing |= e.kind.info().is_some_and(|k| breathes_anywhere(k.name));
        show_swimming(e, at.eyes_in_water);
        // Only a burning mob uses up a cauldron or is put out.
        let burning = e.wounds.exposure.burning();
        at.cauldron = at.cauldron.filter(|_| burning);
        let mut harms = e.wounds.exposure.tick_as(&at, self.tick, FIRE_IMMUNE);
        // Vanilla puts a fire immune mob out at once, so it shows no flames.
        if e.kind.info().is_some_and(|k| fire_immune(k.name)) {
            e.wounds.exposure.fire = e.wounds.exposure.fire.min(0);
        }
        strider::weather(e, &at, &mut harms);
        show_exposure(e);
        let world = e.world().clone();
        if let Some(pos) = at.cauldron {
            self.lower_cauldron(&world, pos);
        }
        if burning && at.powder_snow {
            self.doused_mob(id);
        }
        if at.wither_rose {
            self.wither_mob(id);
        }
        for (kind, amount) in harms {
            self.hurt_mob(data, id, kind, amount);
        }
    }

    /// Follows a tick of movement of a mob, and hurts it when it lands after a long fall.
    pub(crate) fn mob_fell(&mut self, id: EntityId, drop: f64) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        if e.wounds.exposure.fallen <= 0.0 && drop <= 0.0 {
            return;
        }
        let Some((cells, feet, [width, height, _])) = self.mob_box(id) else {
            return;
        };
        let at = cells.around(feet, width, height);
        let floats = self.entities.all.get(&id).is_some_and(|e| {
            let has = |effect| e.wounds.effects.get(effect).is_some();
            has(Effect::SlowFalling) || has(Effect::Levitation)
        });
        let held = floats
            || at.water
            || at.powder_snow
            || cells.holds_a_fall(feet, &self.commands.block_tags)
            || at.lava && self.entities.all.get(&id).is_some_and(strider::strides);
        let landing = cells.landing(feet);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let exposure = &mut e.wounds.exposure;
        if held || (!e.on_ground && drop < 0.0) {
            exposure.fallen = 0.0;
            return;
        }
        exposure.fallen += drop.max(0.0);
        if at.lava {
            exposure.fallen /= 2.0;
        }
        if !e.on_ground {
            return;
        }
        let fallen = std::mem::take(&mut exposure.fallen);
        if fallen <= 0.0 {
            return;
        }
        let (world, at) = (e.world().clone(), e.position);
        self.thudded(&world, id, at);
        self.footstep(id, at, BlockHook::FallOn, fallen);
        let counted = fallen * landing.shorter + landing.extra;
        self.fall_on_mob(id, counted, landing);
    }

    /// Scratches a mob that moved in a sweet berry bush, as it does a player. Foxes and bees
    /// are at home there, and what flies through blocks touches none.
    pub(crate) fn mob_scratched(&mut self, id: EntityId, from: [f64; 3]) {
        let Some((cells, feet, [width, height, _])) = self.mob_body(id) else {
            return;
        };
        if !cells.thorns([from, feet], width, height) {
            return;
        }
        let spared = self.entities.all.get(&id).is_none_or(|e| {
            let name = e.kind.info().map(|k| k.name);
            let body = e.living.as_deref();
            matches!(name, Some("fox" | "bee"))
                || body.is_some_and(|m| matches!(m.aloft, Aloft::Ghosts { .. }))
        });
        if let Some(data) = self.player_settings.combat.clone().filter(|_| !spared) {
            self.hurt_mob(&data, id, "sweet_berry_bush", 1.0);
        }
    }

    pub(crate) fn hurt_mob(&mut self, data: &CombatData, id: EntityId, kind: &str, amount: f32) {
        if let Some((mob, kind)) = self.mob_at(id).zip(data.kind(kind)) {
            let blow = Blow::new(id, Source::environment(kind), amount);
            self.wound(data, mob, &blow);
        }
    }
}
