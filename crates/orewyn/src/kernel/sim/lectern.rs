//! The lectern of a recorded case, which no player is there to use.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::Sim;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::transfer;
use crate::model::item::ContainerData;

impl Sim {
    /// Puts the book of `data` on the lectern at `pos`, open at its page.
    pub fn shelve(&mut self, pos: Pos, data: &ContainerData) {
        transfer::shelve(&mut self.chunks, &mut self.changed, pos, data);
    }

    /// Turns the book on the lectern at `pos` to another page, as a reader does.
    pub fn turn_page(&mut self, pos: Pos, page: i32) {
        let mut data = self.contents(pos);
        if page == data.page {
            return;
        }
        data.page = page;
        self.shelve(pos, &data);
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        if let Some(state) = editor.chunks.state(pos) {
            editor.live(state, |live, level| live.page_turned(level, pos));
        }
    }
}
