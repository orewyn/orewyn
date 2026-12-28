//! A book that a player puts on a lectern, reads there and takes back, as vanilla does.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

use super::container::Kind;
use super::layout::Open;
use crate::kernel::acts::Intent;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::events::wire::PlayerAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ContainerFormat, ItemStack};
use crate::model::statistics::StatType;
use crate::model::{BlockDeed, GameMode, Hand};

/// The buttons of the screen; from `TO_PAGE` on, a button names the page to turn to.
const TAKE_BOOK: &str = "orewyn:player/take-lectern-book";
const PREVIOUS: i32 = 1;
const NEXT: i32 = 2;
const TAKE: i32 = 3;
const TO_PAGE: i32 = 100;

/// The level event of a turned page.
const TURNED: i32 = 1043;

/// Whether the item goes onto a lectern (`#lectern_books`).
fn belongs(stack: &ItemStack) -> bool {
    matches!(
        &*stack.kind.name,
        "minecraft:writable_book" | "minecraft:written_book"
    )
}

/// What a comparator reads: 0 without a book, else 1 on the first page to 15 on the last.
pub(super) fn signal(data: &ContainerData, format: &dyn ContainerFormat) -> u8 {
    let Some((_, book)) = data.items.first() else {
        return 0;
    };
    let last = format.pages(&book.components).saturating_sub(1);
    if last == 0 {
        return 15;
    }
    let page = usize::try_from(data.page).unwrap_or(0).min(last);
    u8::try_from(page * 14 / last + 1).unwrap_or(15)
}

impl State {
    pub(super) fn has_book(&self, world: &str, pos: Pos) -> bool {
        self.property(world, pos, "has_book") == Some("true")
    }

    /// A click on a lectern without a book. Returns what the player did, or `None` when the
    /// lectern leaves the click to what comes next, as one with a book does: its screen.
    pub(crate) fn use_lectern(
        &mut self,
        player: EntityId,
        pos: Pos,
        (hand, hotbar): (Hand, u8),
    ) -> Option<BlockDeed> {
        let world = self.members.get(&player)?.clone();
        if !matches!(self.container_at(&world, pos), Some((Kind::Lectern, _)))
            || self.has_book(&world, pos)
        {
            return None;
        }
        let held = self.inventory(player).in_hand(hand, hotbar)?.clone();
        // As vanilla, any other item does nothing here, and is not used on the lectern.
        if !belongs(&held) {
            return Some(BlockDeed::UsedWithoutItem);
        }
        let book = held.with_count(1)?;
        let book = self.lectern_book(player, (&world, pos), book);
        let data = ContainerData {
            items: vec![(0, book)],
            ..ContainerData::default()
        };
        if self.game_mode(player) != GameMode::Creative {
            self.inventory(player).use_one_of(hand, hotbar);
            self.show_window(player);
        }
        self.write_container(&world, pos, Kind::Lectern, &data);
        self.set_book(&world, pos, true);
        self.block_sound(&world, pos, "item.book.put", 1.0);
        self.count(player, StatType::Used, &held.kind.name, 1);
        Some(BlockDeed::ItemUsedOn)
    }

    /// Sets whether the lectern holds a book, and tells what it powered.
    fn set_book(&mut self, world: &str, pos: Pos, has: bool) {
        let state = self.chunks.get(world).and_then(|chunks| {
            let registry = chunks.registry()?;
            let old = registry.state(chunks.state(pos)?)?;
            let pairs: Vec<(&str, &str)> = old
                .pairs()
                .map(|(key, value)| match key {
                    "has_book" => (key, if has { "true" } else { "false" }),
                    "powered" => (key, "false"),
                    _ => (key, value),
                })
                .collect();
            registry.state_id("minecraft:lectern", &pairs)
        });
        let Some(state) = state else {
            return;
        };
        self.write_blocks(world, &[(pos, state)], true);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world) {
            let [x, y, z] = pos;
            Editor::new(chunks, changed).notify([x, y - 1, z]);
        }
    }

    pub(super) fn lectern_button(&mut self, player: EntityId, open: &Open, button: i32) {
        let data = self.read_container(&open.world, open.used);
        let page = match button {
            PREVIOUS => data.page.saturating_sub(1),
            NEXT => data.page.saturating_add(1),
            TAKE => return self.take_book(player, open, &data),
            _ if button >= TO_PAGE => button - TO_PAGE,
            _ => return,
        };
        self.turn_to(open, data, page);
    }

    fn turn_to(&mut self, open: &Open, mut data: ContainerData, page: i32) {
        let format = self.inventories.data.format.clone();
        let Some(((_, book), format)) = data.items.first().zip(format) else {
            return;
        };
        let last = format.pages(&book.components).saturating_sub(1);
        let page = page.clamp(0, i32::try_from(last).unwrap_or(i32::MAX));
        if page == data.page {
            return;
        }
        data.page = page;
        let (world, pos) = (&open.world, open.used);
        self.write_container(world, pos, Kind::Lectern, &data);
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world)
            && let Some(state) = chunks.state(pos)
        {
            changed.cues.push(Cue::new(
                pos,
                Effect::Level {
                    event: TURNED,
                    data: 0,
                },
            ));
            Editor::new(chunks, changed).live(state, |live, level| live.page_turned(level, pos));
        }
        self.show_viewers(world, pos, None);
    }

    fn take_book(&mut self, player: EntityId, open: &Open, data: &ContainerData) {
        // Vanilla lets no one who may not build take it.
        if self.game_mode(player) == GameMode::Adventure {
            return;
        }
        let Some((_, book)) = data.items.last() else {
            return;
        };
        if !self.watched(TAKE_BOOK) {
            // The lectern has the book, which is all that taking it checks.
            let _ = self.take_book_now(player, open);
        } else if !self.acts.waits(player, TAKE_BOOK) {
            let act = PlayerAct::TakeLecternBook {
                block: open.used,
                item: book.kind.name.clone(),
            };
            self.acts.hold(player, act, Intent::TakeBook(open.clone()));
        }
    }

    pub(crate) fn take_book_now(
        &mut self,
        player: EntityId,
        open: &Open,
    ) -> Result<(), &'static str> {
        if !self.has_open(player, open) {
            return Err("the lectern is closed");
        }
        let mut data = self.read_container(&open.world, open.used);
        let Some((_, book)) = data.items.pop() else {
            return Err("the book is gone");
        };
        data.page = 0;
        let (world, pos) = (&open.world, open.used);
        self.write_container(world, pos, Kind::Lectern, &data);
        self.set_book(world, pos, false);
        self.store_or_drop(player, book);
        // Nobody can read a book that is gone.
        self.shut_lost_lids();
        Ok(())
    }
}
