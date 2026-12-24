//! Writable and written books.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, list, list_at, str_at, text_tag};

use super::Stack;

pub(super) fn writable(stack: &mut Stack) {
    if let Some(pages) = pages(stack) {
        stack.set(
            "minecraft:writable_book_content",
            compound([("pages", pages)]),
        );
    }
}

pub(super) fn written(stack: &mut Stack) {
    let pages = pages(stack);
    let title = stack.take("title");
    let title = title.as_ref().and_then(Nbt::as_str).unwrap_or("");
    let filtered = stack.take("filtered_title");
    let title = filtered_text(title, filtered.as_ref().and_then(Nbt::as_str));
    let mut content = NbtCompound::new().with("title", title);
    for key in ["author", "resolved", "generation"] {
        if let Some(value) = stack.take(key) {
            content.insert(key, value);
        }
    }
    if let Some(pages) = pages {
        content.insert("pages", pages);
    }
    stack.set("minecraft:written_book_content", Nbt::Compound(content));
}

fn filtered_text(raw: &str, filtered: Option<&str>) -> Nbt {
    let mut out = NbtCompound::new().with("raw", text_tag(raw));
    if let Some(filtered) = filtered {
        out.insert("filtered", text_tag(filtered));
    }
    Nbt::Compound(out)
}

/// `pages` with the `filtered_pages` of the same index; `None` without pages.
fn pages(stack: &mut Stack) -> Option<Nbt> {
    let filtered = match stack.take("filtered_pages") {
        Some(Nbt::Compound(c)) => c,
        _ => NbtCompound::new(),
    };
    let tag = NbtCompound::new().with("pages", stack.take("pages")?);
    let pages = list_at(&tag, "pages")?;
    let pages: Vec<Nbt> = pages
        .iter()
        .enumerate()
        .map(|(i, page)| {
            let raw = page.as_str().unwrap_or("");
            filtered_text(raw, str_at(&filtered, &i.to_string()))
        })
        .collect();
    (!pages.is_empty()).then(|| list(pages))
}
