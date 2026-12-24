//! `nearest` against what the vanilla server answered to `/locate structure` on seed 12345
//! (`execute positioned <x> 64 <z> run locate structure <id>`) in a world with no chunk
//! generated, as `<x> <z> <id> <x> <z>`, or `<x> <z> <id> -` where it found none.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Catalog, WorldStructures};
use crate::vanilla::worldgen::stem::Stem;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

const REFERENCE: &str = include_str!("../../../../reference/vanilla/locate.txt");
/// The same for two more seeds, as `<seed> <x> <z> <id> <x> <z>`.
const SEEDS: &str = include_str!("../../../../reference/vanilla/locate_seeds.txt");
/// The same in the Nether and the End on seed 12345, as `<dimension> <x> <z> <id> <x> <z>`.
const DIMS: &str = include_str!("../../../../reference/vanilla/locate_dims.txt");
/// The search radius of the `/locate` command, in placement cells.
const RADIUS: i32 = 100;

/// One row: where the search starts, the structure, and vanilla's answer.
struct Row<'a> {
    line: &'a str,
    from: [i32; 3],
    id: String,
    want: Option<(i32, i32)>,
}

/// The row of `<x> <z> <id> <x> <z>`, recorded as `line`.
fn row(line: &'static str, text: &'static str) -> Row<'static> {
    let f: Vec<&str> = text.split(' ').collect();
    let n = |i: usize| f[i].parse::<i32>().expect("a number");
    Row {
        line,
        from: [n(0), 64, n(1)],
        id: format!("minecraft:{}", f[2]),
        want: (f[3] != "-").then(|| (n(3), n(4))),
    }
}

fn rows() -> Vec<Row<'static>> {
    REFERENCE.lines().map(|line| row(line, line)).collect()
}

/// The rows of the other seeds, by seed.
fn seed_rows() -> BTreeMap<i64, Vec<Row<'static>>> {
    let mut by_seed: BTreeMap<i64, Vec<Row<'static>>> = BTreeMap::new();
    for line in SEEDS.lines() {
        let (seed, text) = line.split_once(' ').expect("a seed");
        let seed = seed.parse().expect("a seed");
        by_seed.entry(seed).or_default().push(row(line, text));
    }
    by_seed
}

/// Answers each row in a world of its own, as the first search of a server is, and gives
/// the rows that differ from vanilla and the time of each.
fn answer(stem: Stem, seed: i64, rows: &[Row<'_>]) -> (Vec<String>, Vec<(Duration, String)>) {
    let dir = super::tests::data_dir();
    let catalog = Arc::new(Catalog::load(&dir).expect("catalog"));
    let terrain = TerrainGenerator::for_stem(&dir, stem, seed).expect("terrain");
    let (mut wrong, mut times) = (Vec::new(), Vec::new());
    for row in rows {
        let structures = WorldStructures::new(Arc::clone(&catalog));
        let started = Instant::now();
        let got = structures
            .nearest(&terrain, &row.id, row.from, RADIUS)
            .expect("lookup")
            .map(|p| (p[0], p[2]));
        times.push((started.elapsed(), row.line.to_owned()));
        if got != row.want {
            wrong.push(format!("{}: got {got:?}", row.line));
        }
    }
    (wrong, times)
}

#[test]
fn nearest_matches_locate() {
    let rows = rows();
    assert!(rows.len() > 300, "{}", rows.len());
    let (wrong, _) = answer(Stem::OVERWORLD, 12_345, &rows);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn nearest_matches_locate_on_other_seeds() {
    let by_seed = seed_rows();
    assert_eq!(by_seed.len(), 2);
    for (seed, rows) in by_seed {
        let (wrong, _) = answer(Stem::OVERWORLD, seed, &rows);
        assert!(wrong.is_empty(), "seed {seed}: {}", wrong.join("\n"));
    }
}

#[test]
fn nearest_matches_locate_in_the_nether_and_the_end() {
    for (name, stem) in [("the_nether", Stem::NETHER), ("the_end", Stem::END)] {
        let prefix = format!("{name} ");
        let of_dimension = |line: &'static str| Some(row(line, line.strip_prefix(&prefix)?));
        let rows: Vec<Row<'_>> = DIMS.lines().filter_map(of_dimension).collect();
        assert!(!rows.is_empty(), "{name}");
        let (wrong, _) = answer(stem, 12_345, &rows);
        assert!(wrong.is_empty(), "{name}: {}", wrong.join("\n"));
    }
}

/// The time of the searches:
/// `cargo test --release -p orewyn-vanilla locate_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn locate_cost() {
    let rows = rows();
    let (_, mut times) = answer(Stem::OVERWORLD, 12_345, &rows);
    times.sort();
    let total: Duration = times.iter().map(|t| t.0).sum();
    eprintln!("{} searches: {total:?} in all", rows.len());
    for (time, line) in times.iter().rev().take(10) {
        eprintln!("{time:?} {line}");
    }
}
