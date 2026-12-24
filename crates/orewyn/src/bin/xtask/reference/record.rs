//! Reads the two runs with `orewyn::storage::anvil`, finds the chunks that depend on the
//! load order, and writes the reference into `data/vanilla/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use orewyn::model::hash_bytes;
use orewyn::storage::anvil::{Compression, WorldFolder};
use orewyn::wire::{Nbt, NbtCompound};
use serde_json::json;

use super::dimension::Dimension;
use super::plan::Batch;
use super::run::Set;
use crate::files::copy_dir;

/// The chunk keys that generation decides. The others (`LastUpdate`,
/// `InhabitedTime`) are the clock of the run.
const GENERATED: [&str; 6] = [
    "status",
    "sections",
    "Heightmaps",
    "block_entities",
    "block_ticks",
    "fluid_ticks",
];

/// What the two runs gave.
pub struct Outcome {
    pub stored: usize,
    pub targets: usize,
    pub order_dependent: Vec<(i32, i32)>,
    /// The targets whose blocks differ between the two runs.
    pub order_dependent_blocks: Vec<(i32, i32)>,
}

/// The digest of what generation decided for one chunk.
fn digest(chunk: &NbtCompound) -> u64 {
    let mut picked = NbtCompound::new();
    for key in GENERATED {
        if let Some(value) = chunk.get(key) {
            picked.insert(key, value.clone());
        }
    }
    let mut bytes = Vec::new();
    picked.encode_named("", &mut bytes);
    hash_bytes(&bytes)
}

/// The digest of the blocks alone: the `Y` and `block_states` of every section. Heightmaps,
/// ticks and light depend on more of the load order than the blocks do.
fn blocks_digest(chunk: &NbtCompound) -> u64 {
    let mut picked = NbtCompound::new();
    if let Some(Nbt::List(sections)) = chunk.get("sections") {
        for (i, section) in sections.items().iter().enumerate() {
            if let Nbt::Compound(c) = section {
                for key in ["Y", "block_states"] {
                    if let Some(v) = c.get(key) {
                        picked.insert(format!("{i}.{key}"), v.clone());
                    }
                }
            }
        }
    }
    let mut bytes = Vec::new();
    picked.encode_named("", &mut bytes);
    hash_bytes(&bytes)
}

/// Copies the first run into `out` as a world folder, and lists the chunks
/// that differ from the second run.
pub fn record(
    first: &WorldFolder,
    second: &WorldFolder,
    out: &Path,
    batches: &[Batch],
    dimension: Dimension,
) -> Result<Outcome> {
    let mut a = first.dimension(dimension.id, false)?;
    let mut b = second.dimension(dimension.id, false)?;
    let world = WorldFolder::new(out);
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    let mut dst = world.dimension(dimension.id, true)?;
    let targets: BTreeSet<_> = batches.iter().flat_map(Batch::chunks).collect();
    let mut order_dependent = BTreeSet::new();
    let mut order_dependent_blocks = BTreeSet::new();
    let mut stored = 0;
    for (x, z) in a.chunks()? {
        let chunk = a.read_nbt(x, z)?.context("a listed chunk vanished")?;
        let other = b.read_nbt(x, z)?;
        // Only the targets are compared: the chunks around them stop at lower
        // statuses that depend on how far each run reached. A target that only
        // one run stored would count as different too.
        if targets.contains(&(x, z)) && other.as_ref().map(digest) != Some(digest(&chunk)) {
            order_dependent.insert((x, z));
        }
        if targets.contains(&(x, z))
            && other.as_ref().map(blocks_digest) != Some(blocks_digest(&chunk))
        {
            order_dependent_blocks.insert((x, z));
        }
        let mut bytes = Vec::new();
        chunk.encode_named("", &mut bytes);
        dst.write_chunk(x, z, &bytes, Compression::Zlib, 0)?;
        stored += 1;
    }
    entities(first, &world, &targets, dimension)?;
    fs::copy(first.level_dat(), world.level_dat())?;
    copy_dir(&first.root().join("data"), &out.join("data"))?;
    Ok(Outcome {
        stored,
        targets: targets.len(),
        order_dependent: order_dependent.into_iter().collect(),
        order_dependent_blocks: order_dependent_blocks.into_iter().collect(),
    })
}

/// Copies the entity chunks of the targets, which vanilla stores apart from the chunks.
fn entities(
    from: &WorldFolder,
    to: &WorldFolder,
    targets: &BTreeSet<(i32, i32)>,
    dimension: Dimension,
) -> Result<()> {
    let mut a = from.entities(dimension.id, false)?;
    let mut dst = to.entities(dimension.id, true)?;
    for &(x, z) in targets {
        if let Some(chunk) = a.read_nbt(x, z)? {
            let mut bytes = Vec::new();
            chunk.encode_named("", &mut bytes);
            dst.write_chunk(x, z, &bytes, Compression::Zlib, 0)?;
        }
    }
    Ok(())
}

/// What `manifest.json` says about one recorded set.
pub struct Manifest<'a> {
    pub version: &'a str,
    pub set: Set,
    pub dimension: Dimension,
    pub seed: i64,
    pub spawn_chunk: (i32, i32),
    pub batches: &'a [Batch],
    pub outcome: &'a Outcome,
    /// Seconds of the forward and the reverse run.
    pub seconds: [f64; 2],
}

/// Writes `manifest.json` next to the world folder.
pub fn write_manifest(out: &Path, m: &Manifest) -> Result<()> {
    let targets: BTreeSet<_> = m.batches.iter().flat_map(Batch::chunks).collect();
    let pairs = |chunks: &mut dyn Iterator<Item = &(i32, i32)>| {
        chunks.map(|(x, z)| [*x, *z]).collect::<Vec<_>>()
    };
    let manifest = json!({
        "version": m.version,
        "set": m.set.name(),
        "dimension": m.dimension.id,
        "seed": m.seed,
        "generate_structures": false,
        "entities": true,
        "spawn_chunk": [m.spawn_chunk.0, m.spawn_chunk.1],
        "targets": pairs(&mut targets.iter()),
        "stored_chunks": m.outcome.stored,
        "order_dependent": pairs(&mut m.outcome.order_dependent.iter()),
        "order_dependent_blocks": pairs(&mut m.outcome.order_dependent_blocks.iter()),
        "seconds_forward": m.seconds[0],
        "seconds_reverse": m.seconds[1],
    });
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    Ok(())
}
