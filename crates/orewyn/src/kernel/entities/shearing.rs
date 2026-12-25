//! What shears and a brush take from a mob, as `Shearable` and `Armadillo.brushOffScute` of
//! 26.4.1: by hand (`handwork`) or from a dispenser
//! ([redstone](../../../../../docs/design/redstone.md#droppers-and-dispensers)).
//!
//! A shorn sheep grows its wool back when it eats (`grazing`).
//!
//! `ponytail:` a shorn bogged stays shorn, and the flower of a copper golem and the block of
//! a sulfur cube stay. Upgrade path: taking the saddle and body armour off a mob (issue 1298). No burst of particles when a mooshroom turns into a cow. Upgrade path: a
//! particle effect of the kernel.

use crate::kernel::item_flow::Cause;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use super::{Entity, living_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, MetadataValue, SoundCategory};

const SALT: u64 = 0x0073_6865_6172;
/// The metadata index and bit of a shorn sheep; the low bits are its colour.
pub(super) const SHORN: (u8, i8) = (18, 0x10);
/// The metadata index and bit of a snow golem that wears its pumpkin, as it does at first.
const PUMPKIN: (u8, i8) = (16, 0x10);
/// The metadata index of a shorn bogged.
const BOGGED_SHORN: u8 = 16;
/// The metadata indices of a custom name, of whether it shows, and of silence and gravity.
const NAMES: std::ops::Range<u8> = 2..6;
/// The metadata index of the kind of a mooshroom.
const MOOSHROOM_KIND: u8 = 18;

/// The byte of the synchronised data at `index`, else `unset`.
fn byte(e: &Entity, index: u8, unset: i8) -> i8 {
    let found = e.metadata.iter().find(|(i, _)| *i == index);
    match found {
        Some((_, MetadataValue::Byte(bits))) => *bits,
        _ => unset,
    }
}

/// The box of a mob.
fn body(e: &Entity) -> Option<Aabb> {
    let (width, height, _) = living_size(e.kind.info()?.name)?;
    let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
    let [width, height] = [width, height].map(|v| f64::from(v) * scale);
    Some(Aabb::of_entity(e.position, width, height))
}

fn block(pos: Pos) -> Aabb {
    let min = pos.map(f64::from);
    Aabb {
        min,
        max: min.map(|v| v + 1.0),
    }
}

impl State {
    /// The mobs of the vanilla kinds in the block at `pos` that no plugin runs.
    pub(super) fn mobs_in(&self, world: &str, pos: Pos) -> Vec<EntityId> {
        let block = block(pos);
        let mobs = self.entities.all.iter().filter(|(_, e)| {
            e.world == world
                && e.owner.is_none()
                && !e.steered
                && !e.wounds.is_dying()
                && body(e).is_some_and(|b| b.intersects(&block))
        });
        mobs.map(|(&id, _)| id).collect()
    }

    /// The players in the block at `pos`, but for spectators.
    fn players_at(&self, world: &str, pos: Pos) -> Vec<EntityId> {
        let block = block(pos);
        let players = self.players.values().copied().filter(|p| {
            self.members.get(p).is_some_and(|w| w == world)
                && self.mode_of(*p) != GameMode::Spectator
                && self
                    .player_box(world, *p)
                    .is_some_and(|b| b.intersects(&block))
        });
        players.collect()
    }

    /// Shears cut the leashes of the first one in the block that has any, else what the
    /// first mob there that is ready for them gives. Returns whether they cut anything.
    pub(crate) fn shear_mobs(&mut self, world: &str, pos: Pos) -> bool {
        let mobs = self.mobs_in(world, pos);
        let holders = self.players_at(world, pos);
        let knots = self.entities.knots.iter().copied().filter(|k| {
            let knot = self.entities.all.get(k);
            knot.is_some_and(|k| {
                k.world == world && crate::kernel::drops::block_of(k.position) == pos
            })
        });
        let ends: Vec<EntityId> = knots.chain(holders).chain(mobs.iter().copied()).collect();
        for id in ends {
            if self.cut_leashes(world, pos, id, None) {
                return true;
            }
        }
        mobs.into_iter()
            .any(|id| self.shear(world, id, SoundCategory::Block))
    }

    /// Takes from the mob what shears take, with its sound in the category of what holds
    /// them. Returns whether the mob was ready for them.
    pub(super) fn shear(&mut self, world: &str, id: EntityId, by: SoundCategory) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let (Some(kind), at) = (e.kind.info().map(|k| k.name), e.position) else {
            return false;
        };
        let baby = e.life.is_baby();
        let height = living_size(kind).map_or(0.0, |s| f64::from(s.1));
        let eyes = living_size(kind).map_or(0.0, |s| f64::from(s.2));
        let mut random = TickRandom::new(&[SALT, self.tick, id.0]);
        match kind {
            "sheep" => {
                let wool = byte(e, SHORN.0, 0);
                if baby || wool & SHORN.1 != 0 {
                    return false;
                }
                self.sound_near(world, at, "entity.sheep.shear", by, (1.0, 1.0));
                let colour = usize::from(wool.cast_unsigned() & 0x0f);
                let dye = crate::model::appearance::DYES.get(colour);
                for _ in 0..=random.next_below(3) {
                    if let Some(dye) = dye {
                        self.drop_off(world, at, 1.0, &format!("minecraft:{dye}_wool"));
                    }
                }
                self.redress(id, SHORN.0, MetadataValue::Byte(wool | SHORN.1));
            }
            "snow_golem" => {
                let worn = byte(e, PUMPKIN.0, PUMPKIN.1);
                if worn & PUMPKIN.1 == 0 {
                    return false;
                }
                self.sound_near(world, at, "entity.snow_golem.shear", by, (1.0, 1.0));
                self.redress(id, PUMPKIN.0, MetadataValue::Byte(worn & !PUMPKIN.1));
                self.drop_off(world, at, eyes, "minecraft:carved_pumpkin");
            }
            "bogged" => {
                if e.metadata
                    .contains(&(BOGGED_SHORN, MetadataValue::Bool(true)))
                {
                    return false;
                }
                self.sound_near(world, at, "entity.bogged.shear", by, (1.0, 1.0));
                for _ in 0..2 {
                    let brown = random.next_below(2) == 0;
                    self.drop_off(world, at, height, mushroom(brown));
                }
                self.redress(id, BOGGED_SHORN, MetadataValue::Bool(true));
            }
            "mooshroom" if !baby => self.shear_mooshroom(world, id, at, height, by),
            _ => return false,
        }
        true
    }

    /// The mooshroom turns into a cow, which keeps its name, and leaves five mushrooms.
    fn shear_mooshroom(
        &mut self,
        world: &str,
        id: EntityId,
        at: [f64; 3],
        height: f64,
        by: SoundCategory,
    ) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let brown = e
            .metadata
            .contains(&(MOOSHROOM_KIND, MetadataValue::Int(1)));
        let named: Vec<_> = e
            .metadata
            .iter()
            .filter(|(i, _)| NAMES.contains(i))
            .cloned()
            .collect();
        let life = e.life;
        self.sound_near(world, at, "entity.mooshroom.shear", by, (1.0, 1.0));
        if let Some(cow) = self.turn_into(id, "cow")
            && let Some(cow) = self.entities.all.get_mut(&cow)
        {
            cow.describe(named);
            cow.life = life;
        }
        for _ in 0..5 {
            self.drop_off(world, at, height, mushroom(brown));
        }
    }

    /// A brush takes a scute from the first grown armadillo in the block. Returns whether
    /// there is one.
    pub(crate) fn brush_mobs(&mut self, world: &str, pos: Pos) -> bool {
        let mobs = self.mobs_in(world, pos);
        mobs.into_iter().any(|id| self.brush(world, id))
    }

    /// Takes a scute from a grown armadillo. Returns whether the mob is one.
    pub(super) fn brush(&mut self, world: &str, id: EntityId) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let armadillo = e.kind.info().is_some_and(|k| k.name == "armadillo");
        if !armadillo || e.life.is_baby() {
            return false;
        }
        let at = e.position;
        self.drop_off(world, at, 0.0, "minecraft:armadillo_scute");
        // The armadillo's own sound, not one of blocks.
        let neutral = SoundCategory::Neutral;
        self.sound_near(world, at, "entity.armadillo.brush", neutral, (1.0, 1.0));
        true
    }

    fn redress(&mut self, id: EntityId, index: u8, value: MetadataValue) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.describe(vec![(index, value)]);
        }
    }

    /// Drops one of the item `up` blocks above the feet of a mob.
    pub(super) fn drop_off(&mut self, world: &str, [x, y, z]: [f64; 3], up: f64, item: &str) {
        let kind = self.inventories.data.table.get(item);
        if let Some(stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            self.making(Cause::Loot, |st| {
                st.drop_from_entity(world, [x, y + up, z], stack);
            });
        }
    }
}

const fn mushroom(brown: bool) -> &'static str {
    if brown {
        "minecraft:brown_mushroom"
    } else {
        "minecraft:red_mushroom"
    }
}
