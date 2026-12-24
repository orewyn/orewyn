//! The `recipeBook` compound of vanilla's player data.

use std::collections::BTreeSet;

use crate::model::item::RecipeBook;
use crate::protocol::{Nbt, NbtCompound, NbtList};

/// Vanilla's keys for the settings of each book, in the order of the protocol.
const SETTINGS: [(&str, &str); 4] = [
    ("isGuiOpen", "isFilteringCraftable"),
    ("isFurnaceGuiOpen", "isFurnaceFilteringCraftable"),
    (
        "isBlastingFurnaceGuiOpen",
        "isBlastingFurnaceFilteringCraftable",
    ),
    ("isSmokerGuiOpen", "isSmokerFilteringCraftable"),
];

pub(super) fn read_book(root: &NbtCompound) -> RecipeBook {
    let Some(book) = root.get("recipeBook").and_then(Nbt::as_compound) else {
        return RecipeBook::default();
    };
    let flag = |key| book.get(key) == Some(&Nbt::Byte(1));
    let names = |key| -> BTreeSet<String> {
        let Some(Nbt::List(list)) = book.get(key) else {
            return BTreeSet::new();
        };
        let names = list.items().iter().filter_map(Nbt::as_str);
        names.map(str::to_owned).collect()
    };
    let mut out = RecipeBook {
        known: names("recipes"),
        highlight: names("toBeDisplayed"),
        ..RecipeBook::default()
    };
    for (settings, (open, filtering)) in out.settings.iter_mut().zip(SETTINGS) {
        settings.open = flag(open);
        settings.filtering = flag(filtering);
    }
    out
}

pub(super) fn write_book(root: &mut NbtCompound, book: &RecipeBook) {
    let mut out = NbtCompound::new();
    for (settings, (open, filtering)) in book.settings.iter().zip(SETTINGS) {
        out.insert(open, Nbt::Byte(settings.open.into()));
        out.insert(filtering, Nbt::Byte(settings.filtering.into()));
    }
    let names = |set: &BTreeSet<String>| {
        let items = set.iter().map(|n| Nbt::String(n.clone())).collect();
        // All items are strings, so the list is never mixed.
        Nbt::List(NbtList::new(items).unwrap_or_default())
    };
    out.insert("recipes", names(&book.known));
    out.insert("toBeDisplayed", names(&book.highlight));
    root.insert("recipeBook", Nbt::Compound(out));
}
