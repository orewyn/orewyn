//! Reads the structure data of a recorded chunk and compares it with Loam's.
#![allow(
    clippy::cast_possible_truncation,
    reason = "a chunk position is packed into a long"
)]

use std::collections::{BTreeMap, BTreeSet};

use loam_protocol::{Decode, Nbt, NbtCompound};
use loam_vanilla::worldgen::structure::{Start, WorldStructures, chunk_structures};

/// The boxes of the pieces of each start, by structure ID.
pub type Starts = BTreeMap<String, Vec<Vec<i32>>>;

pub fn compound<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a NbtCompound> {
    c.get(key).and_then(Nbt::as_compound)
}

pub fn vanilla_starts(chunk: &NbtCompound, laid_out: &BTreeSet<String>) -> Starts {
    let starts = compound(chunk, "structures").and_then(|s| compound(s, "starts"));
    let mut out = Starts::new();
    for (id, start) in starts.into_iter().flat_map(NbtCompound::iter) {
        let start = start.as_compound().unwrap();
        if start.get("id").and_then(Nbt::as_str) == Some("INVALID") {
            continue;
        }
        let mut boxes = Vec::new();
        if laid_out.contains(id)
            && let Some(Nbt::List(children)) = start.get("Children")
        {
            for piece in children.items() {
                if let Some(Nbt::IntArray(b)) = piece.as_compound().unwrap().get("BB") {
                    boxes.push(b.clone());
                }
            }
        }
        out.insert(id.to_owned(), boxes);
    }
    out
}

pub fn mine(
    structures: &WorldStructures,
    starts: &[std::rc::Rc<Start>],
    laid_out: &BTreeSet<String>,
) -> Starts {
    starts
        .iter()
        .map(|s| {
            let id = structures.catalog().structures[s.structure].id.clone();
            let boxes = s
                .piece_boxes()
                .filter(|_| laid_out.contains(&id))
                .map(|b| b.min.iter().chain(&b.max).copied().collect())
                .collect();
            (id, boxes)
        })
        .collect()
}

/// The chunks that the references of `id` name, as vanilla packs them.
pub fn vanilla_references(chunk: &NbtCompound, id: &str) -> BTreeSet<(i32, i32)> {
    let refs = compound(chunk, "structures").and_then(|s| compound(s, "References"));
    match refs.and_then(|r| r.get(id)) {
        Some(Nbt::LongArray(a)) => a.iter().map(|&v| (v as i32, (v >> 32) as i32)).collect(),
        _ => BTreeSet::new(),
    }
}

/// Compares what Loam would save for the starts of a chunk with vanilla's NBT, piece for
/// piece. `liquid_settings` is not written, and `Chest` and `Mob` say whether vanilla has
/// placed the block since. Returns how many starts it compared.
pub fn same_saved_starts(
    structures: &WorldStructures,
    own: &[std::rc::Rc<Start>],
    chunk: &NbtCompound,
    at: (i64, i32, i32),
    wrong: &mut Vec<String>,
) -> usize {
    let data = chunk_structures(structures.catalog(), own, &[]);
    let bytes = loam_storage::anvil::structures_opaque(&data);
    if bytes.is_empty() {
        return 0;
    }
    let mine = NbtCompound::decode(&mut bytes.as_slice()).unwrap();
    let starts = |c| compound(c, "structures").and_then(|s| compound(s, "starts"));
    let theirs = starts(chunk);
    let mut compared = 0;
    for (id, start) in starts(&mine).into_iter().flat_map(NbtCompound::iter) {
        compared += 1;
        let found = theirs
            .and_then(|t| t.get(id))
            .map(|want| difference(want, start));
        if found != Some(None) {
            let found = found
                .flatten()
                .unwrap_or_else(|| "not in vanilla".to_owned());
            wrong.push(format!("{at:?} saved {id}: {found}"));
        }
    }
    compared
}

/// The first place where two NBT values differ, leaving out what Loam does not write.
fn difference(want: &Nbt, got: &Nbt) -> Option<String> {
    match (want, got) {
        (Nbt::Compound(a), Nbt::Compound(b)) => {
            let keys: BTreeSet<&str> = a.iter().chain(b.iter()).map(|(k, _)| k).collect();
            keys.into_iter()
                // `hps`, `Chest` and `Mob` say what was placed when the chunk was saved
                // (ADR 0410).
                .filter(|&k| !matches!(k, "liquid_settings" | "hps" | "Chest" | "Mob"))
                .find_map(|k| match (a.get(k), b.get(k)) {
                    (Some(a), Some(b)) => difference(a, b).map(|d| format!("{k}.{d}")),
                    (a, b) => Some(format!("{k}: {a:?} != {b:?}")),
                })
        }
        (Nbt::List(a), Nbt::List(b)) if a.items().len() == b.items().len() => a
            .items()
            .iter()
            .zip(b.items())
            .enumerate()
            .find_map(|(i, (a, b))| difference(a, b).map(|d| format!("{i}.{d}"))),
        (a, b) => (a != b).then(|| format!("{a:?} != {b:?}")),
    }
}
