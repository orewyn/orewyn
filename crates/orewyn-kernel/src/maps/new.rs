//! An empty map that a player uses becomes a new, blank map of where they stand.

use super::MapShelf;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::map::MapData;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, SoundCategory};

const EMPTY: &str = "minecraft:map";
const FILLED: &str = "minecraft:filled_map";

impl State {
    /// Uses the empty map in a hand. Returns whether the hand held one and a map was made.
    pub(crate) fn fill_map(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> bool {
        let empty = self.held_in(player, hand, hotbar);
        if empty.is_none_or(|s| s.kind.name != EMPTY)
            || self.game_mode(player) == GameMode::Spectator
        {
            return false;
        }
        let Some(atlas) = self.inventories.maps.clone() else {
            return false;
        };
        let Some(filled) = self.new_map(player, &atlas) else {
            return false;
        };
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(hand, hotbar);
        }
        if self.held_in(player, hand, hotbar).is_none() {
            self.inventory(player).set_held(hand, hotbar, Some(filled));
        } else {
            self.store_or_drop(player, filled);
        }
        self.show_window(player);
        self.count(player, StatType::Used, EMPTY, 1);
        self.map_made_sound(player);
        true
    }

    fn map_made_sound(&mut self, player: EntityId) {
        let Some(at) = self.activity.positions.get(&player) else {
            return;
        };
        let at = [at.x, at.y, at.z];
        if let Some(world) = self.members.get(&player).cloned() {
            let name = "minecraft:ui.cartography_table.take_result";
            self.sound_near(&world, at, name, SoundCategory::Player, (1.0, 1.0));
        }
    }

    /// A filled map of the player's surroundings at the closest scale.
    fn new_map(&mut self, player: EntityId, atlas: &MapShelf) -> Option<ItemStack> {
        let world = self.members.get(&player)?.clone();
        let at = self.activity.positions.get(&player)?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let at = [at.x, at.z].map(|v| v.floor() as i32);
        let kind = std::sync::Arc::clone(self.inventories.data.table.get(FILLED)?);
        let base = ItemStack::new(&kind, 1)?;
        let id = atlas.create(MapData::fresh(&world, at, 0))?;
        atlas.store.stamped(&kind, 1, &base, id, None)
    }
}
