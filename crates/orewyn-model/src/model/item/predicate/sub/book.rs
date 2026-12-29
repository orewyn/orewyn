//! `writable_book_content` and `written_book_content`.

use crate::wire::{Nbt, NbtCompound};

use crate::model::item::predicate::PredicateData;
use crate::model::item::predicate::collection::{Collection, Range, compound, list, number};
use crate::model::item::predicate::view::{ItemView, same};

/// What a book has to say.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::model::item::predicate) struct Book {
    written: bool,
    /// The pages, each a string for a writable book and a stored component for a written one.
    pages: Option<Collection<Nbt>>,
    author: Option<String>,
    title: Option<String>,
    generation: Range,
    resolved: Option<bool>,
}

/// A text component in its stored form.
fn text(value: &Nbt, data: &dyn PredicateData) -> Result<Nbt, String> {
    data.component("minecraft:item_name", value)
        .map_err(|_| "not a text component".to_owned())
}

/// A string under `key`, where there is one.
fn string(of: &NbtCompound, key: &str) -> Result<Option<String>, String> {
    let read = |v: &Nbt| {
        let v = v.as_str().ok_or_else(|| format!("`{key}` is a string"))?;
        Ok(v.to_owned())
    };
    of.get(key).map(read).transpose()
}

/// A page or title without the filtered text beside it.
fn raw(value: &Nbt) -> &Nbt {
    value
        .as_compound()
        .and_then(|c| c.get("raw"))
        .unwrap_or(value)
}

impl Book {
    pub(super) fn parse(kind: &str, value: &Nbt, data: &dyn PredicateData) -> Result<Self, String> {
        let of = compound(value)?;
        let written = kind == "written_book_content";
        let page = |page: &Nbt| {
            if written {
                text(page, data)
            } else {
                let page = page.as_str().ok_or("a page is a string")?;
                Ok(Nbt::String(page.to_owned()))
            }
        };
        let pages = of.get("pages").map(|p| Collection::parse(p, &page));
        let mut book = Self {
            written,
            pages: pages.transpose()?,
            author: None,
            title: None,
            generation: Range::ANY,
            resolved: None,
        };
        if written {
            book.author = string(of, "author")?;
            book.title = string(of, "title")?;
            book.generation = Range::field(of, "generation")?;
            let resolved = of.get("resolved").map(|v| number(v).ok_or("not a boolean"));
            book.resolved = resolved.transpose()?.map(|v| v != 0.0);
        }
        Ok(book)
    }

    pub(super) fn holds(&self, item: &ItemView) -> bool {
        let name = if self.written {
            "minecraft:written_book_content"
        } else {
            "minecraft:writable_book_content"
        };
        let Some(held) = item.component(name).and_then(Nbt::as_compound) else {
            return false;
        };
        let is = |want: &Option<String>, key| {
            want.as_ref().is_none_or(|want| {
                let held = held.get(key).map(raw).and_then(Nbt::as_str);
                held == Some(want.as_str())
            })
        };
        let flag = |key| held.get(key).and_then(number).unwrap_or(0.0);
        let pages: Vec<&Nbt> = list(held, "pages")
            .unwrap_or_default()
            .iter()
            .map(raw)
            .collect();
        is(&self.author, "author")
            && is(&self.title, "title")
            && self.generation.holds_number(flag("generation"))
            && self.resolved.is_none_or(|r| (flag("resolved") != 0.0) == r)
            && self
                .pages
                .as_ref()
                .is_none_or(|p| p.holds(&pages, &|want, page| same(want, page)))
    }
}
