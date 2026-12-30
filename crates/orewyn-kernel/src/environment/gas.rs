//! The noxious gas of potent sulfur, which sickens whoever stands in the water at its vent.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance, GameMode};

use super::surroundings::{Cells, WIDTH, floor};

/// Ticks between two looks, and how long the nausea lasts.
const EVERY: u64 = 10;
const NAUSEA: i32 = 80;
/// How far the eyes reach from the middle of a vent, and how much wider than the vent's block
/// the cloud is.
const REACH: f64 = 3.0;
const SPREAD: f64 = 2.5;
/// The most water over the block, plus the vent.
const DEPTH: i32 = 5;

/// Whether the cell is a water source block.
fn source(cells: &Cells<'_>, pos: Pos) -> bool {
    cells.name(pos).is_some_and(|(state, name)| {
        name == "minecraft:water" && cells.property(state, "level") == Some("0")
    })
}

/// The vent of the potent sulfur at `pos`, if it gives off gas.
fn vent(cells: &Cells<'_>, pos: Pos) -> Option<Pos> {
    let (state, name) = cells.name(pos)?;
    let gassy = name == "minecraft:potent_sulfur"
        && matches!(
            cells.property(state, "potent_sulfur_state"),
            Some("wet" | "dormant")
        );
    if !gassy {
        return None;
    }
    let [x, y, z] = pos;
    let above = (1..=DEPTH).map(|up| [x, y + up, z]);
    let vent = above.clone().find(|&at| !source(cells, at))?;
    let (state, name) = cells.name(vent)?;
    (name == "minecraft:water" || cells.registry.is_air(state)).then_some(vent)
}

/// Whether the eyes and the body of a player are in the cloud of the vent at `at`.
// ponytail: vanilla also asks for a clear line from the vent to the player. Upgrade path: a
// ray through the collision shapes.
fn reaches(at: Pos, eyes: [f64; 3], body: Aabb) -> bool {
    let [x, y, z] = at.map(f64::from);
    let cloud = Aabb {
        min: [x - SPREAD, y, z - SPREAD].into(),
        max: [x + 1.0 + SPREAD, y + 1.0, z + 1.0 + SPREAD].into(),
    };
    let middle = [x + 0.5, y + 0.5, z + 0.5];
    let away: f64 = (0..3).map(|i| (eyes[i] - middle[i]).powi(2)).sum();
    away <= REACH * REACH && body.intersects(&cloud)
}

impl State {
    /// Sickens the players at the vents of potent sulfur.
    pub(super) fn breathe_gas(&mut self, player: EntityId) {
        if !(self.tick + player.0).is_multiple_of(EVERY) || self.deaths.is_dead(player) {
            return;
        }
        let spectator = self.worlds.client_of(player).map(|c| c.mode) == Some(GameMode::Spectator);
        if spectator || !self.in_gas(player) {
            return;
        }
        let nausea = EffectInstance {
            ambient: true,
            ..EffectInstance::new(Effect::Nausea, 0, NAUSEA)
        };
        self.give_effect_to(player, nausea);
    }

    fn in_gas(&self, player: EntityId) -> bool {
        let (Some(p), Some(cells)) = (self.activity.positions.get(&player), self.cells_of(player))
        else {
            return false;
        };
        let height = self.player_height(player);
        let body = Aabb::of_entity([p.x, p.y, p.z].into(), WIDTH, height);
        let eyes = [p.x, p.y + height * 0.9, p.z];
        let [x, y, z] = eyes.map(floor);
        // Only a player with the water up to its chin breathes it.
        if !source(&cells, [x, floor(eyes[1] - 1.0), z]) {
            return false;
        }
        let around = (x - 3..=x + 3).flat_map(|x| (z - 3..=z + 3).map(move |z| (x, z)));
        around
            .flat_map(|(x, z)| (y - 8..=y + 2).map(move |y| [x, y, z]))
            .filter_map(|pos| vent(&cells, pos))
            .any(|at| reaches(at, eyes, body))
    }
}
