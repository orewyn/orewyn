//! The components that the instance fills in before a client sees them: `selector`, `score`
//! and `nbt`. It works on the NBT, so that every key it does not fill in stays.

mod nbt;
mod parts;
mod pretty;
mod shown;

use crate::wire::{Nbt, NbtCompound};
pub use nbt::DataSource;
use parts::{compound_of, compounds, extra_of, joined, list, literal, rest, weight};
pub(crate) use pretty::pretty;
pub use shown::Shown;

/// How deep vanilla fills in; what is deeper stays as it is.
const MAX_DEPTH: u8 = 100;
/// The longest page that vanilla keeps filled in, in characters of its JSON.
pub const MAX_PAGE: usize = 32_767;

/// What the parts of a component are filled in from.
pub trait Reader {
    /// The entities that a selector means, or `Err` where vanilla fails.
    ///
    /// # Errors
    ///
    /// The selector is wrong, or the reader may not use it.
    fn find(&mut self, selector: &str) -> Result<Vec<Shown>, String>;

    /// The data of each entity or block of `source`, as the network NBT of a compound; none
    /// for a block that is not loaded or holds none. A command storage is always one, empty
    /// where nothing was stored.
    ///
    /// # Errors
    ///
    /// The source is wrong, or the reader may not use it.
    fn data(&mut self, source: DataSource<'_>) -> Result<Vec<Vec<u8>>, String>;
}

/// A component with its selectors, scores and `nbt` parts filled in.
#[derive(Debug)]
pub struct Filled {
    /// The component.
    pub component: Nbt,
    /// Whether what is filled in alone makes it longer than [`MAX_PAGE`]; it is then as it was.
    pub long: bool,
}

/// Fills in a component.
///
/// # Errors
///
/// A selector or an `nbt` part that is wrong, that the reader may not use, or a score of
/// more than one.
pub fn fill(component: &Nbt, reader: &mut dyn Reader) -> Result<Filled, String> {
    let mut filler = Filler {
        reader,
        size: 0,
        lookups: 0,
    };
    let part = filler.part(component, 0);
    let long = filler.size > MAX_PAGE;
    Ok(Filled {
        component: if long { component.clone() } else { part? },
        long,
    })
}

struct Filler<'a> {
    reader: &'a mut dyn Reader,
    /// At least how long the JSON of what is filled in gets.
    size: usize,
    /// The `nbt` parts read so far.
    lookups: u32,
}

impl Filler<'_> {
    fn part(&mut self, nbt: &Nbt, depth: u8) -> Result<Nbt, String> {
        if depth > MAX_DEPTH {
            return Ok(nbt.clone());
        }
        match nbt {
            Nbt::List(list) => self.list(list.items(), depth),
            Nbt::Compound(c) => self.compound(c, depth).map(Nbt::Compound),
            other => Ok(other.clone()),
        }
    }

    fn list(&mut self, items: &[Nbt], depth: u8) -> Result<Nbt, String> {
        let items = items.iter().map(|i| self.part(i, depth + 1));
        list(items.collect::<Result<_, _>>()?)
    }

    fn compound(&mut self, c: &NbtCompound, depth: u8) -> Result<NbtCompound, String> {
        let mut own = c.clone();
        for key in ["with", "extra", "separator"] {
            if let Some(value) = c.get(key) {
                own.insert(key, self.part(value, depth + 1)?);
            }
        }
        if let Some(hover) = c.get("hover_event").and_then(Nbt::as_compound)
            && hover.get("action").and_then(Nbt::as_str) == Some("show_text")
            && let Some(value) = hover.get("value")
        {
            let mut hover = hover.clone();
            hover.insert("value", self.part(value, depth + 1)?);
            own.insert("hover_event", Nbt::Compound(hover));
        }
        // As vanilla's codec, the first content that a compound has is the one it is.
        if ["text", "translate", "keybind"]
            .iter()
            .any(|k| c.get(k).is_some())
        {
            return Ok(own);
        }
        if let Some(score) = c.get("score") {
            self.score(score)?;
            // ponytail: the instance has no objectives, and vanilla shows nothing for one
            // that it does not have. Upgrade path: read the scoreboard of issue 1724.
            return rest(literal(""), &own);
        }
        if let Some(selector) = c.get("selector").and_then(Nbt::as_str) {
            let names = self.reader.find(selector)?;
            let names: Vec<_> = names.iter().map(Shown::component).collect();
            let separator = own.get("separator");
            // Counted before the names are copied together with what separates them, so
            // that selectors in separators cannot multiply without end.
            self.grow(names.iter())?;
            let between = separator.map_or(1, weight);
            self.add(between.saturating_mul(names.len().saturating_sub(1)))?;
            return rest(joined(names, separator)?, &own);
        }
        if c.get("nbt").is_some() {
            return rest(self.nbt(c, depth)?, &own);
        }
        Ok(own)
    }

    /// Counts parts that are filled in.
    fn grow<'p>(&mut self, parts: impl Iterator<Item = &'p NbtCompound>) -> Result<(), String> {
        let size = parts
            .flat_map(|p| p.iter().map(|(key, value)| key.len() + weight(value)))
            .sum();
        self.add(size)
    }

    fn add(&mut self, size: usize) -> Result<(), String> {
        self.size = self.size.saturating_add(size);
        if self.size > MAX_PAGE {
            return Err("The page is too long".to_owned());
        }
        Ok(())
    }

    /// Fails where vanilla does: the holder of a score is one.
    fn score(&mut self, score: &Nbt) -> Result<(), String> {
        let name = score.as_compound().and_then(|c| c.get("name"));
        let name = name.and_then(Nbt::as_str).ok_or("A score needs a `name`")?;
        if name.starts_with('@') && self.reader.find(name)?.len() > 1 {
            return Err("A score has one holder".to_owned());
        }
        Ok(())
    }
}
