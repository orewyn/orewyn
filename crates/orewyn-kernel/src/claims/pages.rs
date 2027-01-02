//! A lectern that a plugin claims for `page-turn`: its book turned to another page.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;

impl WorldChunks {
    /// Whether a plugin claims `page-turn` of the block at `pos` and the block entity `new`
    /// opens its book at another page than the one that is there. Asked before `new` is set.
    pub(crate) fn turns_page(&self, pos: Pos, new: &[u8]) -> Option<u32> {
        let state = self.state(pos)?;
        self.ticks.claimed.owner(state, BlockHook::PageTurn)?;
        let items = self.live.items.as_deref()?;
        let format = items.format.as_deref()?;
        // The page that the book opens at; none without a book.
        let open = |nbt: &[u8]| {
            let data = format.read(&items.table, nbt);
            let (_, book) = data.items.first()?;
            let last = i32::try_from(format.pages(&book.components).saturating_sub(1));
            Some(data.page.clamp(0, last.unwrap_or(i32::MAX)))
        };
        let (old, new) = (open(self.block_entity(pos)?)?, open(new)?);
        (old != new).then_some(state)
    }
}

impl Editor<'_> {
    /// Runs the core's rule for a turned page, unless a plugin claims the lectern: it then
    /// hears of the page from the block entity that was written.
    pub(crate) fn page_turned(&mut self, state: u32, pos: Pos) {
        let claimed = &self.chunks.ticks.claimed;
        if claimed.owner(state, BlockHook::PageTurn).is_none() {
            self.live(state, |live, level| live.page_turned(level, pos));
        }
    }
}
