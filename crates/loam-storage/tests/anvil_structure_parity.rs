//! The structure parity check: the structure starts and references that `WorldStructures`
//! computes against those in the chunks that the vanilla server wrote with
//! `generate-structures=true` (`cargo xtask reference-chunks --set structures`). Without a
//! recording the test says so and passes.
//!
//! Every stored chunk near a target is compared, whatever its status. `LOAM_PARITY_ALL=1`
//! compares them all, which needs `--release`; the default takes the first hundred.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use loam_protocol::{Decode, Nbt, NbtCompound};
use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::structure::{Catalog, Start, WorldStructures, chunk_structures};
use loam_vanilla::worldgen::terrain::TerrainGenerator;

/// How far around a target chunk the recording holds chunks that have starts.
const MARGIN: i32 = 10;

/// The boxes of the pieces of each start, by structure ID.
type Starts = BTreeMap<String, Vec<Vec<i32>>>;

fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("data/minecraft/worldgen/structure_set").exists())
}

fn compound<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a NbtCompound> {
    c.get(key).and_then(Nbt::as_compound)
}

fn vanilla_starts(chunk: &NbtCompound, laid_out: &BTreeSet<String>) -> Starts {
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

fn mine(structures: &WorldStructures, starts: &[std::rc::Rc<Start>]) -> Starts {
    starts
        .iter()
        .map(|s| {
            let id = structures.catalog().structures[s.structure].id.clone();
            let boxes = s
                .piece_boxes()
                .map(|b| b.min.iter().chain(&b.max).copied().collect())
                .collect();
            (id, boxes)
        })
        .collect()
}

/// The chunks that the references of `id` name, as vanilla packs them.
fn vanilla_references(chunk: &NbtCompound, id: &str) -> BTreeSet<(i32, i32)> {
    let refs = compound(chunk, "structures").and_then(|s| compound(s, "References"));
    match refs.and_then(|r| r.get(id)) {
        Some(Nbt::LongArray(a)) => a.iter().map(|&v| (v as i32, (v >> 32) as i32)).collect(),
        _ => BTreeSet::new(),
    }
}

/// Compares what Loam would save for the jigsaw starts of a chunk with vanilla's NBT, piece
/// for piece. `liquid_settings` is not written. Returns how many starts it compared.
fn same_jigsaw_starts(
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
                .filter(|&k| k != "liquid_settings")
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

#[test]
fn structures_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let Ok(seeds) = std::fs::read_dir(dir.join("reference/structures")) else {
        eprintln!(
            "skipped: no structures reference (run `cargo xtask reference-chunks --accept-eula --set structures`)"
        );
        return;
    };
    let limit = if std::env::var_os("LOAM_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        100
    };
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    // The types whose piece boxes are compared.
    let laid_out: BTreeSet<String> = catalog
        .structures
        .iter()
        .filter(|s| s.kind == "jigsaw" || s.kind == "mineshaft")
        .map(|s| s.id.clone())
        .collect();
    let (mut chunks, mut found, mut referenced) = (0, BTreeMap::<String, usize>::new(), 0);
    let mut saved = 0;
    let mut wrong = Vec::new();
    for seed_dir in seeds.flatten() {
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(seed_dir.path().join("manifest.json")).unwrap(),
        )
        .unwrap();
        let seed = manifest["seed"].as_i64().unwrap();
        let terrain = TerrainGenerator::new(&dir, seed).unwrap();
        let structures = WorldStructures::new(Arc::clone(&catalog));
        let mut regions = WorldFolder::new(seed_dir.path())
            .dimension("minecraft:overworld", false)
            .unwrap();
        let mut near = BTreeSet::new();
        for target in manifest["targets"].as_array().unwrap() {
            let at = |i: usize| target[i].as_i64().unwrap() as i32;
            for dx in -MARGIN..=MARGIN {
                for dz in -MARGIN..=MARGIN {
                    near.insert((at(0) + dx, at(1) + dz));
                }
            }
        }
        let mut compared = 0;
        for &(x, z) in &near {
            if compared >= limit {
                break;
            }
            let Some(nbt) = regions.read_nbt(x, z).unwrap() else {
                continue;
            };
            compared += 1;
            let want = vanilla_starts(&nbt, &laid_out);
            let own = structures.starts(&terrain, (x, z)).unwrap();
            let got = mine(&structures, &own);
            for id in want.keys() {
                *found.entry(id.clone()).or_default() += 1;
            }
            if want != got {
                wrong.push(format!("seed {seed} chunk ({x}, {z}): {want:?} != {got:?}"));
            }
            saved += same_jigsaw_starts(&structures, &own, &nbt, (seed, x, z), &mut wrong);
            // References exist from `structure_references` on; vanilla fills them for every
            // chunk at least at `biomes`.
            let status = nbt.get("status").and_then(Nbt::as_str).unwrap_or_default();
            if status == "minecraft:structure_starts" {
                continue;
            }
            let reached = structures.references(&terrain, (x, z)).unwrap();
            for id in &laid_out {
                let got: BTreeSet<(i32, i32)> = reached
                    .iter()
                    .filter(|s| &structures.catalog().structures[s.structure].id == id)
                    .map(|s| s.chunk)
                    .collect();
                let want = vanilla_references(&nbt, id);
                referenced += want.len();
                if want != got {
                    wrong.push(format!(
                        "seed {seed} chunk ({x}, {z}) references of {id}: {want:?} != {got:?}"
                    ));
                }
            }
        }
        chunks += compared;
    }
    eprintln!(
        "{chunks} chunks compared, {saved} saved jigsaw starts, {referenced} references, starts: {found:?}"
    );
    assert!(
        wrong.is_empty(),
        "{} differences:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}
