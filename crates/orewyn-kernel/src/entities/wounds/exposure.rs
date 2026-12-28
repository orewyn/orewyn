//! What the surroundings do to a mob that can be hurt: fire, water, the blocks around it and
//! long falls, by the rules for players
//! ([ADR-0493](../../../../../docs/adr/ADR-0493-mobs-share-the-exposure-of-players.md)).
//! The world border hurts only players, as vanilla does.
//!
//! `ponytail:` fire, air and falls are not saved with the mob, a burning mob neither looks
//! for water nor melts powder snow, and sweet berry bushes scratch only players. Upgrade
//! path: the `Fire`, `Air` and `fall_distance` tags, the panic goal of 26.4.1, and the
//! player code of [`crate::kernel::environment`] for any body.

use crate::kernel::entities::Role;
use orewyn_contracts::BlockHook;
use orewyn_shared::world::ticks::TickRandom;

use super::mob_size;
use crate::kernel::combat::{CombatData, MAX_AIR, Source, Surroundings, fall_damage};
use crate::kernel::entities::sizes::living_size;
use crate::kernel::entities::walkers::AMPHIBIANS;
use crate::kernel::entities::{Entity, goats};
use crate::kernel::environment::surroundings::Cells;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, MetadataValue, SoundCategory};

/// The ticks before fire catches on an entity that is no player, as in vanilla.
const FIRE_IMMUNE: i32 = -1;
/// The metadata index of the shared flags, the bit of the flames in it, and the index of the
/// ticks frozen.
const FLAGS: u8 = 0;
const ON_FIRE: i8 = 0x01;
const FROZEN: u8 = 7;
/// The mobs that act of the entity type tag `#fall_damage_immune`.
const FALL_IMMUNE: [&str; 5] = ["bat", "bee", "chicken", "magma_cube", "parrot"];

/// Shows the flames and the frost of a mob where its clients see something else, as after a
/// load, which keeps what was shown but not the fire and the cold.
fn show_exposure(e: &mut Entity) {
    let shown = |wanted: u8| {
        e.metadata
            .iter()
            .find(|(i, _)| *i == wanted)
            .map(|(_, v)| v)
    };
    let flags = match shown(FLAGS) {
        Some(MetadataValue::Byte(flags)) => *flags,
        _ => 0,
    };
    let frozen = match shown(FROZEN) {
        Some(MetadataValue::Int(ticks)) => *ticks,
        _ => 0,
    };
    let flames = if e.wounds.exposure.burning() {
        ON_FIRE
    } else {
        0
    };
    let wanted = (flags & !ON_FIRE) | flames;
    if wanted != flags {
        e.describe(vec![(FLAGS, MetadataValue::Byte(wanted))]);
    }
    let cold = e.wounds.exposure.frozen;
    if cold != frozen {
        e.describe(vec![(FROZEN, MetadataValue::Int(cold))]);
    }
}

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

    /// The blocks of the world of a mob that can be hurt, its feet and its size.
    fn mob_body(&self, id: EntityId) -> Option<(Cells<'_>, [f64; 3], [f64; 3])> {
        // `mob_box` is for any mob: one that cannot be hurt lands too.
        self.mob_at(id).and_then(|_| self.mob_box(id))
    }

    fn mob_box(&self, id: EntityId) -> Option<(Cells<'_>, [f64; 3], [f64; 3])> {
        let e = self.entities.all.get(&id)?;
        let (width, height) = mob_size(e)?;
        let eyes = f64::from(living_size(e.kind.info()?.name)?.2 * e.scale());
        let chunks = self.chunks.get(e.world())?;
        let registry = chunks.registry()?;
        let cells = Cells { chunks, registry };
        Some((cells, e.position, [width, height, e.position[1] + eyes]))
    }

    fn around_mob(&self, id: EntityId) -> Option<Surroundings> {
        let (cells, feet, size) = self.mob_body(id)?;
        let [width, height, _] = size;
        let mut at = cells.around(feet, width, height);
        cells.above(&mut at, feet, size);
        let e = self.entities.all.get(&id)?;
        at.magma = e.on_ground && e.vehicle.is_none() && cells.magma_under(feet);
        Some(at)
    }

    /// A fish or a squid holds its breath out of water, not in it, and a fish flops about on the
    /// floor.
    fn out_of_water(&mut self, id: EntityId, at: &mut Surroundings) {
        let tick = self.tick;
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some((swims, drifts)) = e.living.as_ref().map(|b| (b.swims, b.drifts)) else {
            return;
        };
        let amphibian = e.kind.info().is_some_and(|k| AMPHIBIANS.contains(&k.name));
        if amphibian || !(swims || drifts) {
            return;
        }
        at.eyes_in_water = !at.water;
        if at.water {
            e.wounds.exposure.air = MAX_AIR;
            return;
        }
        if !swims || !e.on_ground || e.no_ai || e.wounds.is_dying() {
            return;
        }
        let (high, low) = e.uuid.as_u64_pair();
        let mut random = TickRandom::new(&[high, low, tick]);
        let mut side = || f64::from(random.next_between(-50, 50)) / 1000.0;
        e.velocity = [
            e.velocity[0] + side(),
            e.velocity[1] + 0.4,
            e.velocity[2] + side(),
        ];
        (e.on_ground, e.pushed) = (false, true);
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        // The one sound whose name is not the type's.
        let kind = if kind == "pufferfish" {
            "puffer_fish"
        } else {
            kind
        };
        let (world, at) = (e.world().clone(), e.position);
        let neutral = SoundCategory::Neutral;
        let flop = format!("entity.{kind}.flop");
        self.sound_near(&world, at, &flop, neutral, (1.0, 1.0));
    }

    fn expose_mob(&mut self, data: &CombatData, id: EntityId) {
        let Some(mut at) = self.around_mob(id) else {
            return;
        };
        self.out_of_water(id, &mut at);
        self.shield_cube(id, &mut at);
        let age = self.tick;
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        // Vanilla forgets the fall of a rider.
        if e.vehicle.is_some() {
            e.wounds.exposure.fallen = 0.0;
        }
        let has = |effect| e.wounds.effects.get(effect).is_some();
        at.water_breathing |= has(Effect::WaterBreathing) || has(Effect::ConduitPower);
        at.water_breathing |= e.kind.info().is_some_and(|k| AMPHIBIANS.contains(&k.name));
        let harms = e.wounds.exposure.tick_as(&at, age, FIRE_IMMUNE);
        show_exposure(e);
        for (kind, amount) in harms {
            self.hurt_mob(data, id, kind, amount);
        }
    }

    /// Follows a tick of movement of a mob, and hurts it when it lands after a long fall.
    pub(crate) fn mob_fell(&mut self, id: EntityId, drop: f64) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let kind = e.kind.info().map(|i| i.name);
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
            || cells.holds_a_fall(feet, &self.commands.block_tags);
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
        if kind.is_some_and(|name| FALL_IMMUNE.contains(&name)) {
            return;
        }
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let Some(mob) = self.mob_at(id) else {
            return;
        };
        let counted = fallen * landing.shorter + landing.extra;
        let mut damage = fall_damage(&mob.living, counted, landing.softer);
        if kind == Some("goat") {
            damage -= goats::FALL_REDUCTION;
        }
        if damage > 0.0 {
            self.hurt_mob(&data, id, landing.kind, damage);
        }
    }

    pub(crate) fn hurt_mob(&mut self, data: &CombatData, id: EntityId, kind: &str, amount: f32) {
        if let Some((mob, kind)) = self.mob_at(id).zip(data.kind(kind)) {
            let blow = Blow::new(id, Source::environment(kind), amount);
            self.wound(data, mob, &blow);
        }
    }
}
