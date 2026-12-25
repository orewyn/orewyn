//! The enchantments at an anvil, from the data that the tables are read with.

use orewyn_shared::world::anvil::{AnvilBook, AnvilEnchantment};

use super::Book;
use crate::vanilla::loot::data::key;

impl AnvilBook for Book {
    fn anvil_enchantment(&self, item: &str, id: &str) -> Option<AnvilEnchantment> {
        self.with(|state| {
            let data = &state.tables.data.enchantments;
            let found = data.index(id).and_then(|i| data.get(i));
            Ok(found.map(|(_, e)| AnvilEnchantment {
                max_level: e.max_level,
                cost: e.anvil_cost,
                supports: e.supports(key(item)),
            }))
        })
        .unwrap_or_default()
    }

    fn compatible(&self, a: &str, b: &str) -> bool {
        self.with(|state| {
            let data = &state.tables.data.enchantments;
            let both = data.index(a).zip(data.index(b));
            Ok(both.is_some_and(|(a, b)| data.compatible(a, b)))
        })
        .unwrap_or(false)
    }
}
