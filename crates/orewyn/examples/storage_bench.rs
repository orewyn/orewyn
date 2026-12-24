//! Size, load, save and memory of one world in one storage format:
//! `cargo run --release -p orewyn --example storage_bench -- <storage> <path> [copy-to]`.
//! Run one process for each format, so that the memory numbers are its own. Needs the extracted
//! data in `data/vanilla`.
//!
//! To compare formats, convert one Anvil world with `orewyn convert` first.

#![allow(clippy::print_stdout, reason = "the numbers are the output")]

use std::path::Path;
use std::time::Instant;

use anyhow::Context as _;
use orewyn::config::Config;
use orewyn::instance::convert::{End, WORLD, open};
use orewyn_shared::world::DimensionType;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");

/// Resident memory of this process in KiB; 0 where `/proc` does not say.
fn resident() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    line.and_then(|l| l.trim().trim_end_matches(" kB").parse().ok())
        .unwrap_or(0)
}

/// Bytes of a file, or of every file below a folder.
fn size(path: &Path) -> std::io::Result<u64> {
    if !path.is_dir() {
        return Ok(path.metadata()?.len());
    }
    std::fs::read_dir(path)?.try_fold(0, |sum, e| Ok(sum + size(&e?.path())?))
}

fn main() -> anyhow::Result<()> {
    const USAGE: &str = "usage: storage_bench <storage> <path> [copy-to]";
    let mut args = std::env::args().skip(1);
    let (storage, path) = (args.next().context(USAGE)?, args.next().context(USAGE)?);
    let config = Config::from_toml(&format!("data-dir = {DATA:?}"))?;
    let end = |path: &str| End {
        storage: storage.clone(),
        path: path.to_owned(),
    };
    // A first open of an empty world, so that the registries are not counted below.
    let empty = format!("{path}.bench-empty");
    let overworld = DimensionType::OVERWORLD;
    drop(open(&config, &end(&empty), overworld)?);
    let before = resident();
    let started = Instant::now();
    let (source, _) = open(&config, &end(&path), overworld)?;
    let positions = source.chunks(WORLD).map_err(anyhow::Error::msg)?;
    let chunks = source.load(WORLD, &positions).map_err(anyhow::Error::msg)?;
    let chunks: Vec<_> = chunks.into_iter().flatten().collect();
    let load = started.elapsed();
    let memory = resident().saturating_sub(before);
    println!(
        "{storage}: {} chunks, {} bytes, load {load:?}, memory {memory} KiB",
        chunks.len(),
        size(Path::new(&path))?,
    );
    if let Some(copy) = args.next() {
        let (target, _) = open(&config, &end(&copy), overworld)?;
        let started = Instant::now();
        target.save(WORLD, &chunks).map_err(anyhow::Error::msg)?;
        println!("{storage}: save {:?}", started.elapsed());
    }
    Ok(())
}
