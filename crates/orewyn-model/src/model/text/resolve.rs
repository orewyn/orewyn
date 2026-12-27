//! The components that the instance fills in before a client sees them: `selector`, `score`
//! and `nbt`. It works on the NBT, so that every key it does not fill in stays.

mod shown;

use crate::wire::{Nbt, NbtCompound, NbtList};
pub use shown::Shown;

/// How deep vanilla fills in; what is deeper stays as it is.
const MAX_DEPTH: u8 = 100;
/// The longest page that vanilla keeps filled in, in characters of its JSON.
pub const MAX_PAGE: usize = 32_767;

/// The entities that a selector means, or `Err` where vanilla fails.
pub type Find<'a> = dyn FnMut(&str) -> Result<Vec<Shown>, String> + 'a;

/// A component with its selectors and scores filled in.
#[derive(Debug)]
pub struct Filled {
    /// The component.
    pub component: Nbt,
    /// Whether it still holds an `nbt` part, which is not filled in yet.
    pub unread: bool,
    /// Whether the names alone make it longer than [`MAX_PAGE`]; it is then as it was.
    pub long: bool,
}

/// Fills in a component.
///
/// # Errors
///
/// A selector that is wrong, that the reader may not use, or a score of more than one.
pub fn fill(component: &Nbt, find: &mut Find<'_>) -> Result<Filled, String> {
    let mut filler = Filler {
        find,
        unread: false,
        size: 0,
    };
    let part = filler.part(component, 0);
    let long = filler.size > MAX_PAGE;
    Ok(Filled {
        component: if long { component.clone() } else { part? },
        unread: filler.unread,
        long,
    })
}

struct Filler<'a, 'f> {
    find: &'a mut Find<'f>,
    unread: bool,
    /// At least how long the JSON of the names that are filled in gets.
    size: usize,
}

impl Filler<'_, '_> {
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
            let names = (self.find)(selector)?;
            let names: Vec<_> = names.iter().map(Shown::component).collect();
            let separator = own.get("separator");
            self.grow(&names, separator)?;
            return rest(joined(names, separator)?, &own);
        }
        self.unread |= c.get("nbt").is_some();
        Ok(own)
    }

    /// Counts the names and what separates them before they are copied together, so that
    /// selectors in separators cannot multiply without end.
    fn grow(&mut self, names: &[NbtCompound], separator: Option<&Nbt>) -> Result<(), String> {
        let between = separator.map_or(1, weight);
        let names_weight: usize = names
            .iter()
            .flat_map(|n| n.iter().map(|(key, value)| key.len() + weight(value)))
            .sum();
        let between = between.saturating_mul(names.len().saturating_sub(1));
        self.size = self
            .size
            .saturating_add(names_weight.saturating_add(between));
        if self.size > MAX_PAGE {
            return Err("The page is too long".to_owned());
        }
        Ok(())
    }

    /// Fails where vanilla does: the holder of a score is one.
    fn score(&mut self, score: &Nbt) -> Result<(), String> {
        let name = score.as_compound().and_then(|c| c.get("name"));
        let name = name.and_then(Nbt::as_str).ok_or("A score needs a `name`")?;
        if name.starts_with('@') && (self.find)(name)?.len() > 1 {
            return Err("A score has one holder".to_owned());
        }
        Ok(())
    }
}

/// Fewer characters than the JSON of a tag has.
fn weight(nbt: &Nbt) -> usize {
    match nbt {
        Nbt::String(text) => text.chars().count() + 2,
        Nbt::List(list) => list.items().iter().map(|i| weight(i) + 1).sum(),
        Nbt::Compound(c) => c.iter().map(|(k, v)| k.len() + weight(v)).sum(),
        Nbt::IntArray(a) => a.len() * 2,
        _ => 1,
    }
}

/// A part as a compound, so that it goes into a list beside names.
fn compound_of(nbt: &Nbt) -> Result<NbtCompound, String> {
    Ok(match nbt {
        Nbt::Compound(c) => c.clone(),
        Nbt::String(text) => literal(text),
        // The first part of a list is the parent of the others.
        Nbt::List(parts) => {
            let mut parts = parts.items().iter();
            let mut first = compound_of(parts.next().ok_or("A list of components is empty")?)?;
            let mut extra = match first.get("extra") {
                Some(Nbt::List(extra)) => extra.items().to_vec(),
                _ => Vec::new(),
            };
            for part in parts {
                extra.push(Nbt::Compound(compound_of(part)?));
            }
            if !extra.is_empty() {
                first.insert("extra", compounds(&extra)?);
            }
            first
        }
        _ => return Err("Not a text component".to_owned()),
    })
}

fn compounds(parts: &[Nbt]) -> Result<Nbt, String> {
    let parts = parts.iter().map(|p| compound_of(p).map(Nbt::Compound));
    list(parts.collect::<Result<_, _>>()?)
}

fn literal(text: &str) -> NbtCompound {
    NbtCompound::new().with("text", Nbt::String(text.to_owned()))
}

fn list(items: Vec<Nbt>) -> Result<Nbt, String> {
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| e.to_string())
}

/// One name, or an empty part with the names and what separates them after it.
fn joined(names: Vec<NbtCompound>, separator: Option<&Nbt>) -> Result<NbtCompound, String> {
    let mut names = names.into_iter();
    let first = names.next();
    if names.len() == 0 {
        return Ok(first.unwrap_or_else(|| literal("")));
    }
    let separator = match separator {
        Some(separator) => compound_of(separator)?,
        None => literal(", ").with("color", Nbt::String("gray".to_owned())),
    };
    let separator = Nbt::Compound(separator);
    let mut parts = Vec::new();
    for name in first.into_iter().chain(names) {
        if !parts.is_empty() {
            parts.push(separator.clone());
        }
        parts.push(Nbt::Compound(name));
    }
    Ok(literal("").with("extra", list(parts)?))
}

/// `filled` with the style and the children of the part that it stands for.
fn rest(mut filled: NbtCompound, own: &NbtCompound) -> Result<NbtCompound, String> {
    for (key, value) in own.iter() {
        if !["type", "selector", "separator", "score", "extra"].contains(&key) {
            filled.insert(key, value.clone());
        }
    }
    if let Some(Nbt::List(after)) = own.get("extra") {
        let before = match filled.get("extra") {
            Some(Nbt::List(before)) => before.items(),
            _ => &[],
        };
        let all: Vec<Nbt> = before.iter().chain(after.items()).cloned().collect();
        filled.insert("extra", compounds(&all)?);
    }
    Ok(filled)
}
