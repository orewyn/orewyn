//! The enchanting table, from the data that the tables are read with.

use orewyn_shared::world::enchanting::{BUTTONS, Enchanting, EnchantingTable, Offer};
use orewyn_shared::world::loot::Refused;

use super::Book;
use crate::vanilla::loot::enchanting;

impl EnchantingTable for Book {
    fn offers(&self, on: Enchanting<'_>) -> Result<[Offer; BUTTONS], Refused> {
        self.with(|state| {
            let data = &state.tables.data;
            Ok(enchanting::offers(data, on.item, on.seed, on.bookshelves))
        })
    }

    fn chosen(
        &self,
        on: Enchanting<'_>,
        button: usize,
        cost: i32,
    ) -> Result<Vec<(String, i32)>, Refused> {
        self.with(|state| {
            let data = &state.tables.data;
            Ok(enchanting::chosen(data, on.item, on.seed, button, cost))
        })
    }

    fn number(&self, enchantment: &str) -> Option<i32> {
        self.with(|state| {
            let at = state.tables.data.enchantments.index(enchantment);
            Ok(at.and_then(|at| i32::try_from(at).ok()))
        })
        .ok()
        .flatten()
    }

    fn gives_power(&self, block: &str) -> bool {
        self.tagged("minecraft:enchantment_power_provider", block)
    }

    fn passes_power(&self, block: &str) -> bool {
        self.tagged("minecraft:enchantment_power_transmitter", block)
    }
}

impl Book {
    fn tagged(&self, tag: &str, block: &str) -> bool {
        self.with(|state| Ok(enchanting::tagged(&state.tables.data, tag, block)))
            .unwrap_or(false)
    }
}
