//! Lecterns, as vanilla's `LecternBlock` and `LecternMenu`: a book goes on by hand, everyone
//! reads the same page, a turn gives a pulse and any player who may build takes the book.
//!
//! `ponytail:` a written book is shown as it is: selectors and scores on its pages are not
//! resolved. Upgrade path: vanilla's `WrittenBookContent.resolve` when the book goes on.

use orewyn_shared::world::behaviour::{BlockView, Flags, Pos};

use super::container::Kind;
use super::layout::Open;
use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ContainerData;
use crate::model::statistics::StatType;
use crate::model::{BlockDeed, GameMode, Hand};

/// The buttons of the screen. From [`JUMP`] on, a button names the page to open.
const PREVIOUS: i32 = 1;
const NEXT: i32 = 2;
const TAKE: i32 = 3;
const JUMP: i32 = 100;

impl Editor<'_> {
    /// Gives the lectern at `pos` the state that shows whether a book lies on it.
    pub(crate) fn show_lectern(&mut self, pos: Pos, data: &ContainerData) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        let Some(registry) = self.chunks.registry() else {
            return;
        };
        let (Some(name), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return;
        };
        let has_book = if data.items.is_empty() {
            "false"
        } else {
            "true"
        };
        let properties: Vec<(&str, &str)> = info
            .pairs()
            .map(|(k, v)| (k, if k == "has_book" { has_book } else { v }))
            .collect();
        if let Some(next) = registry.state_id(name, &properties).filter(|&n| n != state) {
            self.change(pos, next, Flags::ALL);
        }
    }
}

impl State {
    /// A click on a lectern without a book: a book goes on it, and anything else does
    /// nothing. `None` for a lectern with a book, whose screen opens, and for other blocks.
    pub(crate) fn use_lectern(
        &mut self,
        player: EntityId,
        pos: Pos,
        hotbar: u8,
    ) -> Option<BlockDeed> {
        let world = self.members.get(&player)?.clone();
        if !matches!(self.container_at(&world, pos), Some((Kind::Lectern, _)))
            || self.property(&world, pos, "has_book") == Some("true")
        {
            return None;
        }
        let held = self.inventory(player).hotbar(hotbar).cloned();
        let book = held.filter(|i| {
            matches!(
                &*i.kind.name,
                "minecraft:writable_book" | "minecraft:written_book"
            )
        });
        let Some(book) = book.and_then(|b| b.with_count(1)) else {
            return Some(BlockDeed::UsedWithoutItem);
        };
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(Hand::Main, hotbar);
            self.show_window(player);
        }
        self.count(player, StatType::Used, &book.kind.name, 1);
        let mut data = ContainerData::default();
        data.items.push((0, book));
        self.write_container(&world, pos, Kind::Lectern, &data);
        self.block_sound(&world, pos, "item.book.put", 1.0);
        Some(BlockDeed::ItemUsedOn)
    }

    /// A button of the lectern screen.
    pub(crate) fn lectern_button(&mut self, player: EntityId, open: &Open, button: i32) {
        if !self.still_valid(player, open) {
            return self.close_screen(player, true);
        }
        let mut data = self.read_container(&open.world, open.used);
        let page = i32::from(data.lectern.page);
        let wanted = match button {
            TAKE => return self.take_book(player, open),
            PREVIOUS => page - 1,
            NEXT => page + 1,
            _ if button >= JUMP => button - JUMP,
            _ => return,
        };
        if !data.turn_to(wanted) {
            return;
        }
        self.write_container(&open.world, open.used, Kind::Lectern, &data);
        self.pulse_lectern(&open.world, open.used);
        self.show_viewers(&open.world, open.used, None);
    }

    fn take_book(&mut self, player: EntityId, open: &Open) {
        let may_build = !matches!(
            self.game_mode(player),
            GameMode::Adventure | GameMode::Spectator
        );
        if !may_build || self.may_change_all(player, [open.used]).is_err() {
            return;
        }
        let mut data = self.read_container(&open.world, open.used);
        let Some((_, book)) = data.items.pop() else {
            return;
        };
        self.write_container(&open.world, open.used, Kind::Lectern, &data);
        // Every screen of it closes, this one too.
        let readers: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(_, i)| {
                let shown = i.open.as_ref();
                shown.is_some_and(|o| o.world == open.world && o.used == open.used)
            })
            .map(|(reader, _)| *reader)
            .collect();
        for reader in readers {
            self.close_screen(reader, true);
        }
        self.store_or_drop(player, book);
        self.show_window(player);
    }

    fn pulse_lectern(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        pulse(chunks, changed, pos);
    }
}

/// The signal of a page turn and its sound.
pub(crate) fn pulse(chunks: &mut WorldChunks, changed: &mut Changed, pos: Pos) {
    let mut editor = Editor::new(chunks, changed);
    if let Some(state) = editor.chunks.state(pos) {
        editor.live(state, |live, level| live.page_turned(level, pos));
    }
}
