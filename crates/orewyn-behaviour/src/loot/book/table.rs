//! The numbers of the enchantments, from the data that the tables are read with.

use orewyn_shared::world::enchanting::EnchantingTable;

use super::Book;

impl EnchantingTable for Book {
    fn number(&self, enchantment: &str) -> Option<i32> {
        self.with(|state| {
            let at = state.tables.data.enchantments.index(enchantment);
            Ok(at.and_then(|at| i32::try_from(at).ok()))
        })
        .ok()
        .flatten()
    }
}
