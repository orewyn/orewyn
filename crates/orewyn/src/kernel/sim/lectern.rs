//! Lecterns in the simulation, which has no players to click them.

use orewyn_shared::world::behaviour::Pos;

use super::Sim;
use crate::kernel::inventory::transfer;
use crate::model::item::{ContainerData, ItemStack};

impl Sim {
    /// Puts `book` on the lectern at `pos`, as the set-up of a recorded case does.
    pub fn put_book(&mut self, pos: Pos, book: ItemStack) {
        let mut data = ContainerData::default();
        data.items.push((0, book));
        transfer::write_lectern(&mut self.chunks, &mut self.changed, pos, &data);
    }

    /// Opens the book of the lectern at `pos` on `page`, as a button of its screen does.
    pub fn turn_page(&mut self, pos: Pos, page: u16) {
        let mut data = self.contents(pos);
        if !data.turn_to(i32::from(page)) {
            return;
        }
        transfer::write_lectern(&mut self.chunks, &mut self.changed, pos, &data);
        crate::kernel::inventory::pulse(&mut self.chunks, &mut self.changed, pos);
    }
}
