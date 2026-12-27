//! Respawn anchors: charged with glowstone, and set as respawn points in the Nether.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::Pos;

use crate::model::{GameMode, NamedSound, PlayerCommand, RespawnPoint, SoundCategory, SoundFrom};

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
            self.sound_of_anchor(&world, pos, "charge");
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
            let yaw = self.activity.positions.get(&player).map_or(0.0, |p| p.yaw);
            let point = RespawnPoint {
                dimension: world,
                pos,
                yaw,
                forced: false,
            };
            self.ask_respawn_point(player, point);
        } else {
            self.remove_block(&world, pos);
            self.blast(&world, pos);
        }
        true
    }

    /// The sound `block.respawn_anchor.<what>` for everyone near.
    pub(super) fn sound_of_anchor(&mut self, world: &str, pos: Pos, what: &str) {
        let at = pos.map(|v| f64::from(v) + 0.5);
        let sound = self.anchor_sound(what);
        self.play_named(world, at, &sound);
    }

    /// The sound of an anchor that spends a charge, for the player who comes back at it.
    pub(crate) fn hear_depleted(&mut self, player: EntityId, pos: Pos) {
        let at = pos.map(|v| f64::from(v) + 0.5);
        let sound = self.anchor_sound("deplete");
        let command = PlayerCommand::Sound(SoundFrom::Place(at), sound);
        self.send_command(player, command);
    }

    fn anchor_sound(&self, what: &str) -> NamedSound {
        NamedSound {
            name: format!("minecraft:block.respawn_anchor.{what}"),
            category: SoundCategory::Block,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        }
    }

    pub(super) fn charges(&self, world: &str, pos: Pos) -> u8 {
        self.property_at(world, pos, "charges")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    }
}
