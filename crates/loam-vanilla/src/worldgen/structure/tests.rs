//! Against the vanilla server's own classes (`reference/StructureReference.java`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Catalog, ElementKind, Piece, Start, WorldStructures};
use crate::worldgen::terrain::TerrainGenerator;

pub(super) const REFERENCE: &str = include_str!("../../../reference/structure.txt");

/// A debug build generates terrain many times slower, so it checks one seed and a smaller
/// sample. `LOAM_STRUCTURES_ALL=1` checks every line.
pub(super) fn thorough() -> bool {
    std::env::var_os("LOAM_STRUCTURES_ALL").is_some()
}

fn seeds() -> &'static [i64] {
    if cfg!(debug_assertions) && !thorough() {
        &[42]
    } else {
        &[42, -7, 123_456_789_012]
    }
}

pub(super) fn data_dir() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.join("data/minecraft/worldgen/structure_set").exists(),
        "no structure data: run `cargo xtask extract-data`"
    );
    dir
}

pub(super) struct World {
    pub(super) terrain: TerrainGenerator,
    pub(super) structures: WorldStructures,
}

pub(super) fn worlds() -> BTreeMap<i64, World> {
    let dir = data_dir();
    let catalog = Arc::new(Catalog::load(&dir).expect("catalog"));
    seeds()
        .iter()
        .map(|&seed| {
            let world = World {
                terrain: TerrainGenerator::new(&dir, seed).expect("terrain"),
                structures: WorldStructures::new(Arc::clone(&catalog)),
            };
            (seed, world)
        })
        .collect()
}

pub(super) fn number(s: &str) -> i32 {
    s.parse().expect("number")
}

/// Ring positions and the placement chunks of every set, biomes aside.
#[test]
fn placements_match_vanilla() {
    let worlds = worlds();
    let mut rings: BTreeMap<i64, Vec<(i32, i32)>> = BTreeMap::new();
    let mut placed: BTreeMap<(i64, String), BTreeSet<(i32, i32)>> = BTreeMap::new();
    for line in REFERENCE.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let seed = || f[1].parse::<i64>().expect("seed");
        match f[0] {
            "ring" => rings
                .entry(seed())
                .or_default()
                .push((number(f[2]), number(f[3]))),
            "place" if worlds.contains_key(&seed()) => {
                let key = (seed(), format!("minecraft:{}", f[2]));
                placed
                    .entry(key)
                    .or_default()
                    .insert((number(f[3]), number(f[4])));
            }
            _ => {}
        }
    }
    for (seed, world) in &worlds {
        let set = world
            .structures
            .catalog()
            .set("minecraft:strongholds")
            .expect("set");
        // A chunk asks only the seats near it, before all positions are known.
        let holds = |c: (i32, i32)| world.structures.is_structure_chunk(&world.terrain, set, c);
        for &(x, z) in &rings[seed][..6] {
            assert!(holds((x, z)), "ring chunk {x} {z} of seed {seed}");
            assert!(!holds((x + 1, z)) && !holds((x, z - 9)), "beside {x} {z}");
        }
        let mine = world.structures.rings(&world.terrain, set).expect("rings");
        assert_eq!(
            mine.all(&world.terrain),
            rings[seed],
            "rings of seed {seed}"
        );
    }
    assert!(placed.len() > 15);
    for ((seed, name), chunks) in &placed {
        let world = &worlds[seed];
        let set = world.structures.catalog().set(name).expect("set");
        let r = if name.ends_with("nether_fossils") {
            16
        } else {
            60
        };
        let mine: BTreeSet<(i32, i32)> = (-r..r)
            .flat_map(|x| (-r..r).map(move |z| (x, z)))
            .filter(|&c| world.structures.is_structure_chunk(&world.terrain, set, c))
            .collect();
        assert_eq!(&mine, chunks, "placement of {name}, seed {seed}");
    }
}

fn describe(world: &World, start: Option<&Start>) -> String {
    let Some(start) = start else {
        return "-".to_owned();
    };
    let id = &world.structures.catalog().structures[start.structure].id;
    id.trim_start_matches("minecraft:").to_owned()
}

/// A piece as `StructureReference` prints it, without the element's nested detail.
fn piece_line(p: &Piece) -> String {
    let b = p.bbox;
    let element = match &p.element.kind {
        ElementKind::Single { template, legacy } => {
            let kind = if *legacy { "LegacySingle" } else { "Single" };
            format!("{kind}[Left[{template}]]")
        }
        ElementKind::List(_) => "List".to_owned(),
        ElementKind::Feature(_) => "Feature".to_owned(),
        ElementKind::Empty => "Empty".to_owned(),
    };
    format!(
        "piece {} {} {} {} {} {} {} {element}",
        b.min[0],
        b.min[1],
        b.min[2],
        b.max[0],
        b.max[1],
        b.max[2],
        format!("{:?}", p.rotation)
            .to_uppercase()
            .replace("WISE", "WISE_")
    )
}

/// The first piece of `start` that differs from the ones vanilla printed for it.
fn piece_mismatch(line: &str, start: &Start, listed: &[&str]) -> Option<String> {
    let built: Vec<String> = start
        .pieces
        .iter()
        .filter_map(|p| p.as_jigsaw())
        .map(piece_line)
        .collect();
    let first = built
        .iter()
        .zip(listed)
        .find(|(a, b)| !b.starts_with(a.as_str()));
    (built.len() != listed.len() || first.is_some()).then(|| format!("pieces of {line}: {first:?}"))
}

/// Every start that the reference tried: the same structure (or none) starts, and jigsaw
/// structures begin with the same piece.
#[test]
fn starts_match_vanilla() {
    let worlds = worlds();
    let (mut total, mut wrong) = (0, Vec::new());
    let lines: Vec<&str> = REFERENCE.lines().collect();
    let (all, step) = (thorough(), if cfg!(debug_assertions) { 41 } else { 7 });
    let mut listed_sets = BTreeSet::new();
    let (mut tried, mut pieces_checked) = (0, 0);
    for (at, line) in lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("try "))
    {
        tried += 1;
        // A sample by default: every seventh, and every start that printed its pieces.
        let listed: Vec<&str> = lines[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("piece "))
            .copied()
            .collect();
        let f: Vec<&str> = line.split(' ').collect();
        let Some(world) = worlds.get(&f[1].parse::<i64>().expect("seed")) else {
            continue;
        };
        // A debug build takes the pieces of one seed only, the villages and the city.
        let pieces_wanted = !listed.is_empty()
            && (!cfg!(debug_assertions)
                || matches!(f[2], "villages" | "ancient_cities") && listed_sets.insert(f[2]));
        if !all && tried % step != 0 && !pieces_wanted {
            continue;
        }
        let set = world
            .structures
            .catalog()
            .set(&format!("minecraft:{}", f[2]))
            .expect("set");
        let start = world
            .structures
            .start(&world.terrain, set, (number(f[3]), number(f[4])))
            .expect("start");
        let mut mine = describe(world, start.as_ref());
        let mut theirs = f[5].to_owned();
        if let Some(first) = start
            .as_ref()
            .and_then(|s| s.pieces.first())
            .filter(|p| p.as_jigsaw().is_some())
        {
            let b = first.bounding_box();
            mine = format!(
                "{mine} {:?} {:?} {}",
                b.min,
                b.max,
                start.as_ref().map_or(0, |s| s.pieces.len())
            );
            let n = |i: usize| number(f[i]);
            theirs = format!(
                "{theirs} {:?} {:?} {}",
                [n(6), n(7), n(8)],
                [n(9), n(10), n(11)],
                f[12]
            );
        }
        total += 1;
        if let (false, Some(start)) = (listed.is_empty(), start.as_ref()) {
            pieces_checked += start.pieces.len();
            wrong.extend(piece_mismatch(line, start, &listed));
        }
        if mine != theirs {
            wrong.push(format!("{line}\n    got {mine}"));
        }
    }
    assert!(
        total > 15 && pieces_checked > 20,
        "{total} {pieces_checked}"
    );
    assert!(
        wrong.is_empty(),
        "{} of {total} differ:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(30)].join("\n")
    );
}
