//! A book that a player saves or signs.

use crate::kernel::events::ingest::{MAX_PAGE_CHARS, MAX_PAGES, MAX_TITLE_CHARS};
use crate::kernel::events::wire::PlayerAct;
use crate::kernel::inventory::{HOTBAR, OFF_HAND};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

use super::Intent;

const EDIT_BOOK: &str = "orewyn:player/edit-book";
const WRITABLE: &str = "minecraft:writable_book";

/// The slot of the inventory that the packet's `slot` names: the hotbar or the off hand.
fn own_slot(slot: u8) -> Option<usize> {
    match slot {
        0..=8 => Some(HOTBAR + usize::from(slot)),
        40 => Some(OFF_HAND),
        _ => None,
    }
}

impl State {
    /// Takes what the book screen sends, as vanilla's `handleEditBook`.
    pub(crate) fn edit_book(
        &mut self,
        player: EntityId,
        slot: i32,
        pages: &[String],
        title: Option<&str>,
    ) {
        let Some(slot) = u8::try_from(slot).ok().filter(|s| own_slot(*s).is_some()) else {
            return;
        };
        let too_long = |s: &str, most| s.chars().count() > most;
        if pages.len() > MAX_PAGES
            || pages.iter().any(|p| too_long(p, MAX_PAGE_CHARS))
            || title.is_some_and(|t| too_long(t, MAX_TITLE_CHARS))
        {
            return;
        }
        let Some(book) = self.writable_book(player, slot) else {
            return;
        };
        if !self.watched(EDIT_BOOK) {
            self.write_book(player, slot, pages, title);
        } else if !self.acts.waits(player, EDIT_BOOK) {
            let act = PlayerAct::EditBook {
                slot,
                pages: pages.to_vec(),
                title: title.map(str::to_owned),
            };
            self.acts.hold(player, act, Intent::Book(book));
        }
    }

    pub(super) fn writable_book(&mut self, player: EntityId, slot: u8) -> Option<ItemStack> {
        let stack = self.inventory(player).own.get(own_slot(slot)?)?.as_ref()?;
        (&*stack.kind.name == WRITABLE).then(|| stack.clone())
    }

    /// Puts the pages into the book in `slot`; with a title it becomes a written book.
    pub(super) fn write_book(
        &mut self,
        player: EntityId,
        slot: u8,
        pages: &[String],
        title: Option<&str>,
    ) {
        let (Some(book), Some(at)) = (self.writable_book(player, slot), own_slot(slot)) else {
            return;
        };
        let author = self.player_name(player);
        let data = &self.inventories.data;
        let signed = title.map(|t| (t, author.as_str()));
        let written = data
            .format
            .as_ref()
            .and_then(|f| f.edit_book(&data.table, &book, pages, signed));
        if let Some(written) = written {
            if let Some(slot) = self.inventory(player).own.get_mut(at) {
                *slot = Some(written);
            }
            self.show_window(player);
        }
    }
}
