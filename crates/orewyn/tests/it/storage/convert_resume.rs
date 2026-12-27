//! A conversion to or from Linear that is killed with `kill -9`, at whatever point it has
//! reached, and run again gives the same files as one that was never stopped.
//!
//! "The same" is the files of the world and every chunk in them, not their bytes: a region file
//! holds the time of each write, and an Anvil one the sectors of a write that was cut off.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a test file; the child prints how far it is"
)]

use orewyn::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use orewyn::protocol::{Nbt, NbtCompound, NbtList};
use orewyn::storage::anvil::{
    AnvilStorage, Compression, LinearRegion, RegionFile, RegionFormat, Regions, WorldFolder,
};
use orewyn::storage::convert;
use orewyn_shared::world::{Chunk, DimensionType, Preset};

use crate::storage::anvil_helpers::{VERSION, codec, overworld, stone_chunk};

const WORLD: &str = "orewyn:world";
/// Regions of the source, and chunks in each: more than one batch of a save, so a kill can
/// land inside a region as well as between two.
const REGIONS: i32 = 4;
const CHUNKS: i32 = 80;

fn open(format: RegionFormat, path: &Path) -> AnvilStorage {
    let storage = AnvilStorage::new(codec(VERSION)).with_region_format(format);
    storage
        .open(WORLD, path.to_str().unwrap(), &overworld())
        .unwrap();
    storage
}

/// What `orewyn convert` does with two open worlds.
fn run(from: RegionFormat, source: &Path, to: RegionFormat, target: &Path) {
    let source = open(from, source);
    let target = open(to, target);
    target.world_ready(WORLD, 7, None, &Preset::Normal).unwrap();
    convert(&source, &target, WORLD, |p| {
        println!("converted {}", p.done);
    })
    .unwrap();
}

fn positions() -> impl Iterator<Item = (i32, i32)> {
    (0..REGIONS).flat_map(|r| (0..CHUNKS).map(move |i| (r * 32 + i % 32, i / 32)))
}

/// A world with terrain, entities and points of interest.
fn create(format: RegionFormat, path: &Path) {
    let storage = open(format, path);
    let chunks: Vec<Chunk> = positions()
        .map(|(x, z)| stone_chunk(&codec(VERSION), x, z))
        .collect();
    storage.save(WORLD, &chunks).unwrap();
    let folder = WorldFolder::new(path);
    let id = DimensionType::OVERWORLD;
    let pig = NbtCompound::new().with("id", Nbt::String("minecraft:pig".into()));
    let pigs = Nbt::List(NbtList::new(vec![Nbt::Compound(pig)]).unwrap());
    let section = Nbt::Compound(NbtCompound::new().with("Valid", Nbt::Byte(1)));
    for (regions, key, value) in [
        (folder.entities(id, true), "Entities", pigs),
        (folder.poi(id, true), "Sections", section),
    ] {
        let mut regions = regions.unwrap();
        for (x, z) in positions().step_by(7) {
            let mut entry = NbtCompound::new()
                .with("DataVersion", Nbt::Int(VERSION))
                .with(key, value.clone());
            if key == "Entities" {
                entry.insert("Position", Nbt::IntArray(vec![x, z]));
            }
            let mut bytes = Vec::new();
            entry.encode_named("", &mut bytes);
            regions
                .write_chunk(x, z, &bytes, Compression::Zlib, 1)
                .unwrap();
        }
    }
}

/// Every file under `root`, by its path inside it.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path.strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    found.sort();
    found
}

/// The entries of the region files of one part of the world, by chunk.
fn entries(mut regions: Regions) -> BTreeMap<(i32, i32), Vec<u8>> {
    let found = regions.chunks().unwrap();
    found
        .into_iter()
        .map(|(x, z)| {
            let entry = regions.read_nbt(x, z).unwrap().unwrap();
            let mut bytes = Vec::new();
            entry.encode_named("", &mut bytes);
            ((x, z), bytes)
        })
        .collect()
}

/// The files of a world, and what its chunks, entities and points of interest are.
#[derive(Debug, PartialEq)]
struct Content {
    files: Vec<PathBuf>,
    chunks: Vec<Option<Chunk>>,
    sidecars: [BTreeMap<(i32, i32), Vec<u8>>; 2],
}

fn content(format: RegionFormat, path: &Path) -> Content {
    let storage = open(format, path);
    let mut stored = storage.chunks(WORLD).unwrap();
    stored.sort_unstable();
    let chunks = storage.load(WORLD, &stored).unwrap();
    let folder = WorldFolder::new(path);
    let id = DimensionType::OVERWORLD;
    let sidecars = [folder.entities(id, false), folder.poi(id, false)];
    Content {
        files: files(path),
        chunks,
        sidecars: sidecars.map(|r| entries(r.unwrap())),
    }
}

/// Run as a child: converts one folder into another until it is done or killed.
#[test]
fn converter() {
    let Ok(job) = std::env::var("OREWYN_CONVERT_JOB") else {
        return;
    };
    let (to_linear, folders) = job.split_once(':').unwrap();
    let (source, target) = folders.split_once(':').unwrap();
    let (from, to) = directions(to_linear == "true");
    run(from, Path::new(source), to, Path::new(target));
}

/// The formats of the source and the target.
const fn directions(to_linear: bool) -> (RegionFormat, RegionFormat) {
    if to_linear {
        (RegionFile::FORMAT, LinearRegion::FORMAT)
    } else {
        (LinearRegion::FORMAT, RegionFile::FORMAT)
    }
}

/// Starts a child that converts and kills it `delay` after it reports its `batches`th batch.
fn kill_a_converter(job: &str, batches: usize, delay: Duration) {
    let module = module_path!().split_once("::").map_or("", |(_, m)| m);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([&format!("{module}::converter"), "--exact", "--nocapture"])
        .env("OREWYN_CONVERT_JOB", job)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut seen = 0;
    let mut line = String::new();
    while seen < batches {
        line.clear();
        assert!(
            out.read_line(&mut line).unwrap() > 0,
            "the child stopped early"
        );
        seen += usize::from(line.contains("converted "));
    }
    std::thread::sleep(delay);
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_killed_conversion_resumes_to_the_same_world() {
    for to_linear in [true, false] {
        let (from, to) = directions(to_linear);
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        create(from, &source);
        let unbroken = dir.path().join("unbroken");
        run(from, &source, to, &unbroken);
        let expected = content(to, &unbroken);
        assert_eq!(expected.chunks.len(), positions().count());
        let mut partial = 0;
        // Kills early, in the middle and late, each a different way into the next region.
        for (round, (batches, millis)) in [(1, 0), (2, 7), (3, 23)].into_iter().enumerate() {
            let target = dir.path().join(format!("killed-{round}"));
            let job = format!("{to_linear}:{}:{}", source.display(), target.display());
            kill_a_converter(&job, batches, Duration::from_millis(millis));
            let left = open(to, &target).chunks(WORLD).unwrap().len();
            partial += usize::from(left < positions().count());
            run(from, &source, to, &target);
            let resumed = content(to, &target);
            assert_eq!(resumed.files, expected.files, "{to:?}, round {round}");
            assert_eq!(resumed.sidecars, expected.sidecars, "{to:?}, round {round}");
            // Not `assert_eq!`: a failure would print every block of every chunk.
            assert!(resumed == expected, "chunks differ: {to:?}, round {round}");
        }
        assert!(
            partial > 0,
            "every child finished before it was killed: {to:?}"
        );
    }
}
