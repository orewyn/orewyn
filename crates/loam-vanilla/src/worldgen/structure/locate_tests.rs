//! `nearest` against what the vanilla server answered to `/locate structure` on seed 12345
//! (`execute positioned <x> 64 <z> run locate structure <id>`) in a world with no chunk
//! generated, as `<x> <z> <id> <x> <z>`, or `<x> <z> <id> -` where it found none.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Catalog, WorldStructures};
use crate::worldgen::terrain::TerrainGenerator;

const REFERENCE: &str = include_str!("../../../reference/locate.txt");
/// The search radius of the `/locate` command, in placement cells.
const RADIUS: i32 = 100;

/// One row: where the search starts, the structure, and vanilla's answer.
struct Row<'a> {
    line: &'a str,
    from: [i32; 3],
    id: String,
    want: Option<(i32, i32)>,
}

fn rows() -> Vec<Row<'static>> {
    let row = |line: &'static str| {
        let f: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| f[i].parse::<i32>().expect("a number");
        Row {
            line,
            from: [n(0), 64, n(1)],
            id: format!("minecraft:{}", f[2]),
            want: (f[3] != "-").then(|| (n(3), n(4))),
        }
    };
    REFERENCE.lines().map(row).collect()
}

/// Answers each row in a world of its own, as the first search of a server is, and gives
/// the rows that differ from vanilla and the time of each.
fn answer(rows: &[Row<'_>]) -> (Vec<String>, Vec<(Duration, String)>) {
    let dir = super::tests::data_dir();
    let catalog = Arc::new(Catalog::load(&dir).expect("catalog"));
    let terrain = TerrainGenerator::new(&dir, 12_345).expect("terrain");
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
    let (wrong, _) = answer(&rows);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The time of the searches:
/// `cargo test --release -p loam-vanilla locate_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn locate_cost() {
    let rows = rows();
    let (_, mut times) = answer(&rows);
    times.sort();
    let total: Duration = times.iter().map(|t| t.0).sum();
    eprintln!("{} searches: {total:?} in all", rows.len());
    for (time, line) in times.iter().rev().take(10) {
        eprintln!("{time:?} {line}");
    }
}
