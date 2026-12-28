//! The pieces that a filled part is put together from.

use crate::wire::{Nbt, NbtCompound, NbtList};

/// Fewer characters than the JSON of a tag has.
pub(super) fn weight(nbt: &Nbt) -> usize {
    match nbt {
        Nbt::String(text) => text.chars().count() + 2,
        Nbt::List(list) => list.items().iter().map(|i| weight(i) + 1).sum(),
        Nbt::Compound(c) => c.iter().map(|(k, v)| k.len() + weight(v)).sum(),
        Nbt::IntArray(a) => a.len() * 2,
        _ => 1,
    }
}

/// A part as a compound, so that it goes into a list beside names.
pub(super) fn compound_of(nbt: &Nbt) -> Result<NbtCompound, String> {
    Ok(match nbt {
        Nbt::Compound(c) => c.clone(),
        Nbt::String(text) => literal(text),
        // The first part of a list is the parent of the others.
        Nbt::List(parts) => {
            let mut parts = parts.items().iter();
            let mut first = compound_of(parts.next().ok_or("A list of components is empty")?)?;
            let mut extra = extra_of(&first).to_vec();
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

/// The parts that are appended to `component`.
pub(super) fn extra_of(component: &NbtCompound) -> &[Nbt] {
    match component.get("extra") {
        Some(Nbt::List(extra)) => extra.items(),
        _ => &[],
    }
}

pub(super) fn compounds(parts: &[Nbt]) -> Result<Nbt, String> {
    let parts = parts.iter().map(|p| compound_of(p).map(Nbt::Compound));
    list(parts.collect::<Result<_, _>>()?)
}

pub(super) fn literal(text: &str) -> NbtCompound {
    NbtCompound::new().with("text", Nbt::String(text.to_owned()))
}

pub(super) fn list(items: Vec<Nbt>) -> Result<Nbt, String> {
    NbtList::new(items)
        .map(Nbt::List)
        .map_err(|e| e.to_string())
}

/// One name, or an empty part with the names and what separates them after it.
pub(super) fn joined(
    names: Vec<NbtCompound>,
    separator: Option<&Nbt>,
) -> Result<NbtCompound, String> {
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

/// The keys that say what a part is filled in with.
const CONTENT: [&str; 12] = [
    "type",
    "selector",
    "separator",
    "score",
    "extra",
    "nbt",
    "interpret",
    "plain",
    "source",
    "entity",
    "block",
    "storage",
];

/// `filled` with the style and the children of the part that it stands for.
pub(super) fn rest(mut filled: NbtCompound, own: &NbtCompound) -> Result<NbtCompound, String> {
    for (key, value) in own.iter() {
        if !CONTENT.contains(&key) {
            filled.insert(key, value.clone());
        }
    }
    if let Some(Nbt::List(after)) = own.get("extra") {
        let before = extra_of(&filled).iter();
        let all: Vec<Nbt> = before.chain(after.items()).cloned().collect();
        filled.insert("extra", compounds(&all)?);
    }
    Ok(filled)
}
