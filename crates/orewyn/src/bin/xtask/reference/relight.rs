//! `cargo xtask reference-chunks --set light [--dimension nether]`: record the `light` sets.
//!
//! The light that vanilla stores while it generates can be older than the blocks: a feature of a
//! later chunk places leaves next to a chunk that is already lit, and the stored light stays. So
//! the `light` set is a copy of the `features` set with the light removed, which the vanilla
//! server then loads and lights again from the final blocks, with the ticks frozen.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::{Compression, Regions, WorldFolder};
use serde_json::Value;

use super::dimension::Dimension;
use super::server::Server;
use crate::files::copy_dir;

/// Not the port of a recording run, so that both can run at once. The later line wins.
const OWN_PORT: &str = "server-port=25599\n";

/// How long vanilla may take to light every target.
const TIMEOUT: Duration = Duration::from_mins(30);

/// Records `light/<seed>` for every `features/<seed>` under `reference`.
pub fn run(
    java: &str,
    jar: &Path,
    scratch: &Path,
    reference: &Path,
    dimension: Dimension,
) -> Result<()> {
    let features = reference.join("features");
    let mut seeds: Vec<_> = fs::read_dir(&features)
        .with_context(|| {
            format!(
                "no {}: record it first with `cargo xtask reference-chunks --accept-eula \
                 --set features --dimension {}`",
                features.display(),
                dimension.name
            )
        })?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<_, _>>()?;
    seeds.sort();
    for seed in seeds {
        let out = reference.join("light").join(&seed);
        eprintln!("light {}: lighting again", seed.display());
        relight(java, jar, scratch, &features.join(&seed), &out, dimension)?;
    }
    Ok(())
}

/// The chunks of `manifest` whose light can be compared: the targets whose 8 neighbours are
/// also `full`, so that vanilla had every block that can light them.
fn inner_targets(manifest: &Value, regions: &mut Regions) -> Result<Vec<(i32, i32)>> {
    let mut targets = Vec::new();
    for pair in manifest["targets"].as_array().context("no targets")? {
        let at = |i: usize| pair[i].as_i64().and_then(|v| i32::try_from(v).ok());
        let (x, z) = (at(0).context("bad target")?, at(1).context("bad target")?);
        let mut full = true;
        for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
            let chunk = regions.read_nbt(x + dx, z + dz)?;
            full &= chunk.as_ref().is_some_and(is_full);
        }
        if full {
            targets.push((x, z));
        }
    }
    Ok(targets)
}

fn is_full(chunk: &NbtCompound) -> bool {
    chunk.get("status").and_then(Nbt::as_str) == Some("minecraft:full")
}

/// Removes the light of a chunk, so that vanilla computes it again when it loads the chunk.
fn strip_light(chunk: &mut NbtCompound) -> Result<()> {
    chunk.remove("isLightOn");
    let Some(Nbt::List(sections)) = chunk.get("sections") else {
        return Ok(());
    };
    let mut stripped = sections.items().to_vec();
    for section in &mut stripped {
        if let Nbt::Compound(c) = section {
            c.remove("SkyLight");
            c.remove("BlockLight");
        }
    }
    chunk.insert("sections", Nbt::List(NbtList::new(stripped)?));
    Ok(())
}

fn strip_world(world: &WorldFolder, dimension: Dimension) -> Result<()> {
    let mut regions = world.dimension(dimension.id, false)?;
    for (x, z) in regions.chunks()? {
        let mut chunk = regions.read_nbt(x, z)?.context("a listed chunk vanished")?;
        if is_full(&chunk) {
            strip_light(&mut chunk)?;
            let mut bytes = Vec::new();
            chunk.encode_named("", &mut bytes);
            regions.write_chunk(x, z, &bytes, Compression::Zlib, 0)?;
        }
    }
    Ok(())
}

fn all_lit(world: &WorldFolder, dimension: Dimension, targets: &[(i32, i32)]) -> Result<bool> {
    let mut regions = world.dimension(dimension.id, false)?;
    Ok(targets.iter().all(|&(x, z)| {
        // A region file that the server is writing may not read yet.
        regions.read_nbt(x, z).is_ok_and(|chunk| {
            chunk.is_some_and(|c| is_full(&c) && c.get("isLightOn") == Some(&Nbt::Byte(1)))
        })
    }))
}

fn relight(
    java: &str,
    jar: &Path,
    scratch: &Path,
    features: &Path,
    out: &Path,
    dimension: Dimension,
) -> Result<()> {
    let text = fs::read_to_string(features.join("manifest.json"))?;
    let mut manifest: Value = serde_json::from_str(&text)?;
    if scratch.exists() {
        fs::remove_dir_all(scratch)?;
    }
    let root = scratch.join("world");
    copy_dir(features, &root)?;
    fs::remove_file(root.join("manifest.json"))?;
    let world = WorldFolder::new(&root);
    let targets = inner_targets(&manifest, &mut world.dimension(dimension.id, false)?)?;
    strip_world(&world, dimension)?;
    let seed = manifest["seed"].as_i64().context("no seed")?;
    let mut server = Server::start(java, jar, scratch, seed, OWN_PORT)?;
    // Block and fluid ticks would change the blocks that the light belongs to.
    server.command("tick freeze")?;
    for &at in &targets {
        server.command(&dimension.forceload(at, at))?;
    }
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(5));
        server.command("save-all flush")?;
        std::thread::sleep(Duration::from_secs(5));
        if all_lit(&world, dimension, &targets)? {
            break;
        }
        if started.elapsed() > TIMEOUT {
            server.stop()?;
            bail!("vanilla did not light every chunk in {TIMEOUT:?}");
        }
    }
    server.stop()?;
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    copy_dir(&root, out)?;
    manifest["set"] = "light".into();
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    eprintln!("wrote {}: {} chunks lit", out.display(), targets.len());
    Ok(())
}
