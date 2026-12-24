//! Respawn anchors: charged with glowstone, and set as respawn points in the Nether.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::Pos;

use crate::model::{GameMode, RespawnPoint};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most charges an anchor holds.
const FULL: u8 = 4;

impl State {
    /// A click on a respawn anchor with the item in `hotbar`. Returns whether it did
    /// something.
    pub(crate) fn use_anchor(&mut self, player: EntityId, pos: Pos, hotbar: u8) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if self.name_of_block(&world, pos) != Some("minecraft:respawn_anchor") {
            return false;
        }
        let charges = self.charges(&world, pos);
        let held = self.hotbar_item(player, hotbar);
        if held.as_deref() == Some("minecraft:glowstone") && charges < FULL {
            self.set_property(&world, pos, "charges", &(charges + 1).to_string());
            if self.game_mode(player) != GameMode::Creative {
                self.inventory(player).use_one(hotbar);
                self.show_window(player);
            }
            return true;
        }
        if charges == 0 {
            return false;
        }
        let nether = self
            .chunks
            .get(&world)
            .is_some_and(|c| c.dimension() == Dimension::NETHER);
        if nether {
            let yaw = self.parts.positions.get(&player).map_or(0.0, |p| p.yaw);
            let point = RespawnPoint {
                dimension: world,
                pos,
                yaw,
                forced: false,
            };
            self.set_respawn_point(player, point);
        } else {
            // ponytail: the anchor only vanishes. Upgrade path: the explosion of issue 202.
            self.remove_block(&world, pos);
        }
        true
    }

    pub(super) fn charges(&self, world: &str, pos: Pos) -> u8 {
        self.property_at(world, pos, "charges")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }
}
