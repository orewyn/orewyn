//! The pages of a written book that has not been resolved yet.

use crate::model::{MAX_PAGE, Reader, fill};
use crate::storage::json::to_json;
use crate::wire::{Nbt, NbtCompound, NbtList};

use super::decode;
use super::held::encoded;

const CONTENT: &str = "minecraft:written_book_content";

/// The components with the pages filled in and the book marked as resolved. `None` if they
/// hold no written book that still has to be.
pub(super) fn resolve(components: &[u8], reader: &mut dyn Reader) -> Option<Vec<u8>> {
    let mut components = decode(components);
    let mut content = components.get(CONTENT)?.as_compound()?.clone();
    if matches!(content.get("resolved"), Some(Nbt::Byte(v)) if *v != 0) {
        return None;
    }
    let pages = match content.get("pages") {
        Some(Nbt::List(pages)) => pages.items(),
        _ => &[],
    };
    let mut book = Book {
        reader,
        long: false,
    };
    let filled: Vec<Nbt> = pages.iter().map(|p| book.page(p)).collect();
    // Vanilla leaves a book with a page that gets too long as it was.
    if !book.long && !filled.is_empty() {
        content.insert("pages", Nbt::List(NbtList::new(filled).ok()?));
    }
    content.insert("resolved", Nbt::Byte(1));
    components.insert(CONTENT, Nbt::Compound(content));
    Some(encoded(&components))
}

struct Book<'a> {
    reader: &'a mut dyn Reader,
    long: bool,
}

impl Book<'_> {
    /// A page is a component, or one beside its filtered form.
    fn page(&mut self, page: &Nbt) -> Nbt {
        let Some(forms) = page.as_compound().filter(|c| c.get("raw").is_some()) else {
            return self.component(page);
        };
        let mut filled = NbtCompound::new();
        for (key, value) in forms.iter() {
            filled.insert(key, self.component(value));
        }
        Nbt::Compound(filled)
    }

    fn component(&mut self, component: &Nbt) -> Nbt {
        // Nothing is filled in after a page that is too long, and a page that vanilla
        // fails on stays as it is.
        let filled = (!self.long).then(|| fill(component, self.reader).ok());
        let Some(filled) = filled.flatten() else {
            return component.clone();
        };
        self.long |= filled.long;
        let json = to_json(&filled.component).to_string();
        self.long |= json.encode_utf16().count() > MAX_PAGE;
        filled.component
    }
}
