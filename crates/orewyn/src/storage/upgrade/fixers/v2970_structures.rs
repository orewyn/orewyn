//! 2970: a structure is a configured structure; some are chosen by the biomes around.

use crate::protocol::{Nbt, NbtCompound};

use super::structure_names::{self, Conversion};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(2970, "rename the structures to configured structures")
};

fn items(c: Option<&Nbt>) -> &[Nbt] {
    match c {
        Some(Nbt::List(l)) => l.items(),
        _ => &[],
    }
}

/// The names in the biome palettes of every chunk section.
fn biomes(chunk: &NbtCompound) -> Vec<String> {
    items(chunk.get("sections"))
        .iter()
        .filter_map(Nbt::as_compound)
        .filter_map(|s| s.get("biomes").and_then(Nbt::as_compound))
        .flat_map(|b| items(b.get("palette")))
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect()
}

/// The new name of the structure `old`, `None` if vanilla does not know it.
fn configured(old: &str, chunk_biomes: &[&str]) -> Option<&'static str> {
    let Conversion { fallback, by_biome } = structure_names::conversion(old)?;
    // The name that most palette entries point to; the first one wins a tie.
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for biome in chunk_biomes {
        let Some((name, _)) = by_biome.iter().find(|(_, list)| list.contains(biome)) else {
            continue;
        };
        match counts.iter_mut().find(|(n, _)| n == name) {
            Some((_, c)) => *c += 1,
            None => counts.push((name, 1)),
        }
    }
    let best = counts.iter().rev().max_by_key(|(_, c)| *c);
    Some(best.map_or(fallback, |(name, _)| name))
}

fn starts(map: &mut NbtCompound, chunk_biomes: &[&str]) {
    let mut out = NbtCompound::new();
    for (key, start) in map.iter() {
        let Some(start) = start.as_compound() else {
            continue;
        };
        if start.get("id").and_then(Nbt::as_str).unwrap_or("INVALID") == "INVALID" {
            continue;
        }
        if let Some(name) = configured(&key.to_ascii_lowercase(), chunk_biomes)
            && out.get(name).is_none()
        {
            let start = start.clone().with("id", Nbt::String(name.to_owned()));
            out.insert(name, Nbt::Compound(start));
        }
    }
    *map = out;
}

fn references(map: &mut NbtCompound, chunk_biomes: &[&str]) {
    let mut out = NbtCompound::new();
    for (key, value) in map.iter() {
        let Nbt::LongArray(chunks) = value else {
            continue;
        };
        if chunks.is_empty() {
            continue;
        }
        if let Some(name) = configured(&key.to_ascii_lowercase(), chunk_biomes) {
            let mut all = match out.get(name) {
                Some(Nbt::LongArray(before)) => before.clone(),
                _ => Vec::new(),
            };
            all.extend(chunks);
            out.insert(name, Nbt::LongArray(all));
        }
    }
    *map = out;
}

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    let owned = biomes(chunk);
    let chunk_biomes: Vec<&str> = owned.iter().map(String::as_str).collect();
    child(chunk, "structures", |s| {
        child(s, "starts", |m| {
            starts(m, &chunk_biomes);
            Ok(())
        })?;
        child(s, "References", |m| {
            references(m, &chunk_biomes);
            Ok(())
        })
    })
}
