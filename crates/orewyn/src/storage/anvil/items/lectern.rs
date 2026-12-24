//! The open page of a lectern: `Page` beside its `Book`.

use crate::model::item::LecternData;
use crate::wire::{Nbt, NbtCompound};

use super::int;

const PAGE: &str = "Page";
const LECTERN: &str = "minecraft:lectern";

/// The page and, from the content of the book, how many pages there are.
pub(super) fn read(c: &NbtCompound) -> LecternData {
    let page = int(c.get(PAGE)).and_then(|p| u16::try_from(p).ok());
    LecternData {
        page: page.unwrap_or(0),
        pages: pages(c),
    }
}

fn pages(c: &NbtCompound) -> u16 {
    let Some(Nbt::Compound(book)) = c.get("Book") else {
        return 0;
    };
    let Some(Nbt::Compound(components)) = book.get("components") else {
        return 0;
    };
    let contents = [
        "minecraft:written_book_content",
        "minecraft:writable_book_content",
    ];
    let pages = contents.iter().find_map(|key| match components.get(key) {
        Some(Nbt::Compound(content)) => content.get("pages"),
        _ => None,
    });
    match pages {
        Some(Nbt::List(pages)) => u16::try_from(pages.items().len()).unwrap_or(u16::MAX),
        _ => 0,
    }
}

/// Keeps the page while there is a book, as vanilla does.
pub(super) fn write(c: &mut NbtCompound, block_entity: &str, data: LecternData) {
    if block_entity != LECTERN {
        return;
    }
    if c.get("Book").is_some() {
        c.insert(PAGE, Nbt::Int(data.page.into()));
    } else {
        c.remove(PAGE);
    }
}
