//! What shears and a brush take from a mob, as in vanilla 26.4.1: by hand (`handwork`) or from a
//! dispenser ([redstone](../../../../docs/design/redstone.md#droppers-and-dispensers)).
//!
//! A shorn sheep grows its wool back when it eats (`grazing`).
//!
//! Shears also take the block of a sulfur cube and the poppy of a copper golem, which each
//! wears as gear. The owner of a pet takes its armour off (`pet_armor`).
//!
//! `ponytail:` a shorn bogged stays shorn, and only a poppy comes off a copper golem, also where
//! a data pack adds to `#shearable_from_copper_golem`. Upgrade path: item tags in the kernel.
//! The saddle and the armour of a mount stay on. Upgrade path: a rule of its provider.
//! No burst of particles when a mooshroom turns into a cow. Upgrade path: a particle effect of
//! the kernel.

use crate::kernel::item_flow::Cause;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use super::{Entity, living_size};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{DROP_CHANCE, ItemStack, index_of};
use crate::model::{EquipmentSlot, GameMode, MetadataValue, SoundCategory};

/// The metadata index and bit of a shorn sheep; the low bits are its colour.
pub(super) const SHORN: (u8, i8) = (18, 0x10);
/// The metadata index and bit of a snow golem that wears its pumpkin, as it does at first.
pub(super) const PUMPKIN: (u8, i8) = (16, 0x10);
/// The metadata index of a shorn bogged.
pub(super) const BOGGED_SHORN: u8 = 16;

/// The gear slot whose item shears take from a mob of the type.
pub(super) fn sheared_slot(kind: &str) -> Option<EquipmentSlot> {
    match kind {
        "sulfur_cube" => Some(EquipmentSlot::Body),
        // The antenna of a copper golem is its saddle slot.
        "copper_golem" => Some(EquipmentSlot::Saddle),
        _ => None,
    }
}

/// The byte of the synchronised data at `index`, else `unset`.
pub(super) fn byte(e: &Entity, index: u8, unset: i8) -> i8 {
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
    Some(Aabb::of_entity(e.position.into(), width, height))
}

impl State {
    /// The mobs of the vanilla kinds in the block at `pos` that no plugin runs.
    pub(super) fn mobs_in(&self, world: &str, pos: Pos) -> Vec<EntityId> {
        let block = Aabb::of_block(pos.into());
        let mobs = self.entities.all.of(world).filter(|(_, e)| {
            e.has_body() && !e.wounds.is_doomed() && body(e).is_some_and(|b| b.intersects(&block))
        });
        mobs.map(|(&id, _)| id).collect()
    }

    /// Those of `mobs` that no plugin spawned: what a mob of a plugin gives is its
    /// plugin's matter.
    fn without_plugins(&self, mut mobs: Vec<EntityId>) -> Vec<EntityId> {
        mobs.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| e.owner.is_none())
        });
        mobs
    }

    /// The players in the block at `pos`, but for spectators.
    fn players_at(&self, world: &str, pos: Pos) -> Vec<EntityId> {
        let block = Aabb::of_block(pos.into());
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
                k.world() == world && crate::kernel::drops::block_of(k.position) == pos
            })
        });
        let ends: Vec<EntityId> = knots.chain(holders).chain(mobs.iter().copied()).collect();
        for id in ends {
            if self.cut_leashes(world, pos, id, None) {
                return true;
            }
        }
        let mobs = self.without_plugins(mobs);
        mobs.into_iter()
            .any(|id| self.shear(world, id, SoundCategory::Block))
    }

    /// Takes from the mob what shears take, with its sound in the category of what holds
    /// them. Returns whether the mob was ready for them.
    pub(super) fn shear(&mut self, world: &str, id: EntityId, by: SoundCategory) -> bool {
        let Some(drops) = self.shear_yield(id) else {
            return false;
        };
        self.shear_with(world, id, by, drops);
        true
    }

    /// Shears the mob, which is ready for it, and drops `drops` where it is.
    pub(super) fn shear_with(
        &mut self,
        world: &str,
        id: EntityId,
        by: SoundCategory,
        drops: Vec<ItemStack>,
    ) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (Some(kind), at) = (e.kind.info().map(|k| k.name), e.position) else {
            return;
        };
        let height = living_size(kind).map_or(0.0, |s| f64::from(s.1));
        let worn = sheared_slot(kind);
        let eyes = living_size(kind).map_or(0.0, |s| f64::from(s.2));
        let wool = byte(e, SHORN.0, 0);
        let pumpkin = byte(e, PUMPKIN.0, PUMPKIN.1);
        let becomes = self.mob_rules(world, kind).shearing.and_then(|s| s.becomes);
        // A sulfur cube makes its own sound as it lets go, as loud as its size.
        let (sound, by, volume) = match kind {
            "sulfur_cube" => (
                "entity.sulfur_cube.eject".to_owned(),
                SoundCategory::Neutral,
                0.8,
            ),
            _ => (format!("entity.{kind}.shear"), by, 1.0),
        };
        self.sound_near(world, at, &sound, by, (volume, 1.0));
        let up = match kind {
            "sheep" => {
                self.redress(id, SHORN.0, MetadataValue::Byte(wool | SHORN.1));
                1.0
            }
            "snow_golem" => {
                let bare = MetadataValue::Byte(pumpkin & !PUMPKIN.1);
                self.redress(id, PUMPKIN.0, bare);
                eyes
            }
            "bogged" => {
                self.redress(id, BOGGED_SHORN, MetadataValue::Bool(true));
                height
            }
            // The top of a grown cube, which holds a block.
            "sulfur_cube" => height * 2.0,
            "copper_golem" => 1.5,
            _ => height,
        };
        if let Some(slot) = worn {
            self.empty_slot(id, slot);
        }
        if let Some(becomes) = becomes {
            self.turn_into(id, &becomes);
        }
        let [x, y, z] = at;
        for stack in drops {
            self.making(Cause::Loot, |st| {
                st.drop_from_entity(world, [x, y + up, z], stack);
            });
        }
    }

    /// A brush takes a scute from the first grown armadillo in the block. Returns whether
    /// there is one.
    pub(crate) fn brush_mobs(&mut self, world: &str, pos: Pos) -> bool {
        let mobs = self.without_plugins(self.mobs_in(world, pos));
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

    /// Empties a gear slot, whose next item drops by the usual chance again.
    fn empty_slot(&mut self, id: EntityId, slot: EquipmentSlot) {
        self.set_gear(id, slot, None);
        if let Some(gear) = self.entities.all.get_mut(&id).and_then(|e| e.gear.as_mut()) {
            gear.chances[index_of(slot)] = DROP_CHANCE;
        }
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
