//! The `nbt` part: the values that a path leads to in the data of entities, of a block or of
//! a command storage.

use super::pretty::pretty;
use super::{Filler, compound_of, compounds, literal};
use crate::wire::nbt::path::NbtPath;
use crate::wire::{Nbt, NbtCompound};

/// The most `nbt` parts that one component reads, as vanilla limits its resolving.
const MAX_LOOKUPS: u32 = 65_536;

/// Where an `nbt` part reads in the world.
#[derive(Debug, Clone, Copy)]
pub enum DataSource<'a> {
    /// The entities that a selector means.
    Entity(&'a str),
    /// The block entity at these coordinates.
    Block(&'a str),
}

impl Filler<'_> {
    pub(super) fn nbt(&mut self, c: &NbtCompound, depth: u8) -> Result<NbtCompound, String> {
        let flag = |key| matches!(c.get(key), Some(Nbt::Byte(v)) if *v != 0);
        let (interpret, plain) = (flag("interpret"), flag("plain"));
        if interpret && plain {
            return Err("`interpret` and `plain` can't both be on".to_owned());
        }
        let path = c.get("nbt").and_then(Nbt::as_str);
        // A part has a path; the empty one, which `host:nbt` takes for the whole, is none.
        let path = path.filter(|p| !p.is_empty());
        let path = path.and_then(|p| NbtPath::parse(p).ok());
        let path = path.ok_or("Invalid NBT path")?;
        let text = |key| c.get(key).and_then(Nbt::as_str);
        let source = text("entity")
            .map(DataSource::Entity)
            .or_else(|| text("block").map(DataSource::Block));
        if source.is_none() && text("storage").is_none() {
            return Err("An `nbt` part needs a source".to_owned());
        }
        self.lookups += 1;
        if self.lookups > MAX_LOOKUPS {
            return Ok(literal(""));
        }
        let data = match source {
            Some(source) => {
                let data = self.reader.data(source)?;
                let data = data
                    .iter()
                    .map(|d| NbtCompound::decode_stored(&mut d.as_slice()));
                data.collect::<Result<_, _>>().map_err(|e| e.to_string())?
            }
            // ponytail: the instance has no command storage, and vanilla reads one that was
            // never written as empty. Upgrade path: read the storage of a `/data` command.
            None => vec![NbtCompound::new()],
        };
        let separator = match c.get("separator") {
            Some(separator) => compound_of(&self.part(separator, depth + 1)?)?,
            None => literal(", "),
        };
        let mut parts = Vec::new();
        for tag in data.iter().flat_map(|d| path.get(d)) {
            let part = if interpret {
                // Vanilla leaves out a value that is no component or cannot be filled in.
                let filled = component(&tag).then(|| self.part(&tag, depth + 1));
                let Some(Ok(part)) = filled else {
                    continue;
                };
                compound_of(&part)?
            } else {
                pretty(&tag, !plain)?
            };
            if !parts.is_empty() {
                parts.push(separator.clone());
            }
            parts.push(part);
            self.grow(parts.last().into_iter())?;
        }
        appended(parts)
    }
}

/// Whether a tag is a component as far as vanilla's codec goes.
fn component(tag: &Nbt) -> bool {
    match tag {
        Nbt::String(_) => true,
        Nbt::List(list) => !list.items().is_empty() && list.items().iter().all(component),
        Nbt::Compound(c) => [
            "text",
            "translate",
            "keybind",
            "score",
            "selector",
            "nbt",
            "object",
        ]
        .iter()
        .any(|key| c.get(key).is_some()),
        _ => false,
    }
}

/// The first part with the others after it, so that they take its style.
fn appended(parts: Vec<NbtCompound>) -> Result<NbtCompound, String> {
    let mut parts = parts.into_iter();
    let mut first = parts.next().unwrap_or_else(|| literal(""));
    if parts.len() > 0 {
        let mut extra = match first.get("extra") {
            Some(Nbt::List(extra)) => extra.items().to_vec(),
            _ => Vec::new(),
        };
        extra.extend(parts.map(Nbt::Compound));
        first.insert("extra", compounds(&extra)?);
    }
    Ok(first)
}
