//! Magma, sweet berry bushes, and what a player keeps of fire, air and cold between visits.

use orewyn_shared::world::physics::Aabb;

use crate::model::{EquipmentSlot, SavedExposure};

use crate::kernel::blocks::write::Editor;
use crate::kernel::combat::{Exposure, Surroundings};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::surroundings::{Cells, DEFLATE, WIDTH, cells};

/// The least sideways move in a berry bush that scratches.
const STIRS: f64 = 0.003;

impl Cells<'_> {
    /// Whether a move scratches: sideways, and into a grown sweet berry bush.
    pub(crate) fn thorns(&self, [from, to]: [[f64; 3]; 2], width: f64, height: f64) -> bool {
        if (to[0] - from[0]).abs() < STIRS && (to[2] - from[2]).abs() < STIRS {
            return false;
        }
        let body = Aabb::of_entity(to.into(), width, height).shrunk(DEFLATE);
        cells(body).any(|pos| {
            self.name(pos).is_some_and(|(state, name)| {
                name == "minecraft:sweet_berry_bush" && self.property(state, "age") != Some("0")
            })
        })
    }
}

impl State {
    /// Takes away, without drops, the powder snow that a burning player is in, as vanilla does; not
    /// where the player may not change blocks.
    pub(super) fn melt_powder_snow(&mut self, player: EntityId) {
        let Some(p) = self.activity.positions.get(&player) else {
            return;
        };
        let height = self.player_height(player);
        let body = Aabb::of_entity([p.x, p.y, p.z].into(), WIDTH, height).shrunk(DEFLATE);
        let Some(cells_of) = self.cells_of(player) else {
            return;
        };
        let snow: Vec<_> = cells(body)
            .filter(|&pos| {
                let name = cells_of.name(pos);
                name.is_some_and(|(_, name)| name == "minecraft:powder_snow")
            })
            .collect();
        for pos in snow {
            if self.may_change_all(player, [pos]).is_err() {
                continue;
            }
            let Some(world) = self.members.get(&player) else {
                return;
            };
            if let Some(chunks) = self.chunks.get_mut(world) {
                let changed = self.blocks.changed.entry(world.clone()).or_default();
                Editor::new(chunks, changed).remove_broken(pos);
            }
        }
    }

    /// Sets whether magma burns the feet, and spares who wears Frost Walker from it and
    /// from campfires (`#burn_from_stepping`).
    ///
    /// `ponytail:` the block under the middle of the player, as for every block that is
    /// stepped on. Upgrade path: vanilla's supporting block.
    pub(super) fn heat_underfoot(&self, player: EntityId, at: &mut Surroundings) {
        let Some(p) = self.activity.positions.get(&player).copied() else {
            return;
        };
        let body = self.bodies.get(&player);
        let steps = body.is_some_and(|b| b.on_ground && !b.stance.sneaking);
        at.magma = steps
            && self
                .cells_of(player)
                .is_some_and(|c| c.magma_under([p.x, p.y, p.z]));
        if !at.magma && at.campfire.is_none() {
            return;
        }
        let worn = self.enchantments_in(player, EquipmentSlot::Feet);
        let data = self.player_settings.combat.as_ref();
        if data.is_some_and(|d| worn.iter().any(|&on| d.enchantments.spares_stepping(on))) {
            at.magma = false;
            at.campfire = None;
        }
    }

    /// A move inside a grown sweet berry bush scratches.
    pub(crate) fn scratched(&mut self, player: EntityId, from: [f64; 3], to: [f64; 3]) {
        let height = self.player_height(player);
        let cells = self.cells_of(player);
        if cells.is_some_and(|c| c.thorns([from, to], WIDTH, height)) {
            self.harm(player, "sweet_berry_bush", 1.0);
        }
    }

    /// Takes up the fire, air and cold that a player left with, and shows them.
    pub(crate) fn join_exposure(&mut self, player: EntityId, saved: Option<SavedExposure>) {
        let Some(saved) = saved else {
            return;
        };
        let before = Exposure::default();
        let after = Exposure {
            air: saved.air,
            fire: saved.fire,
            frozen: saved.frozen,
            ..before
        };
        *self.exposure(player) = after;
        self.show_exposure(player, &before, &after);
    }

    /// What is saved of a player's fire, air and cold. One who is dead comes back without.
    pub(crate) fn saved_exposure(&self, player: EntityId) -> SavedExposure {
        let fighter = self.melee.fighters.get(&player);
        let alive = fighter.filter(|_| !self.deaths.is_dead(player));
        alive.map_or_else(SavedExposure::default, |f| {
            let exposure = f.exposure();
            SavedExposure {
                air: exposure.air,
                fire: exposure.fire,
                frozen: exposure.frozen,
            }
        })
    }
}
