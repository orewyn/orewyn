//! A disc that a player puts into a jukebox or takes out of it by hand, as vanilla's
//! `JukeboxBlock` does.

use orewyn_shared::world::behaviour::Pos;

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{BlockDeed, GameMode, Hand};

impl State {
    /// A click on a jukebox: its disc comes out, or else the held disc goes in. Returns what
    /// the player did, or `None` when the jukebox leaves the click to the held item.
    pub(crate) fn use_jukebox(
        &mut self,
        player: EntityId,
        pos: Pos,
        hotbar: u8,
    ) -> Option<BlockDeed> {
        let world = self.members.get(&player)?.clone();
        if !matches!(self.container_at(&world, pos), Some((Kind::Jukebox, _))) {
            return None;
        }
        if let Some((_, disc)) = self.read_container(&world, pos).items.into_iter().next() {
            self.set_disc(&world, pos, None);
            self.pop_above(&world, pos, disc);
            return Some(BlockDeed::UsedWithoutItem);
        }
        let held = self.inventory(player).hotbar(hotbar)?;
        held.kind.song?;
        let disc: ItemStack = held.with_count(1)?;
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(Hand::Main, hotbar);
            self.show_window(player);
        }
        self.set_disc(&world, pos, Some(disc));
        self.custom(player, "minecraft:play_record", 1);
        Some(BlockDeed::ItemUsedOn)
    }
}
