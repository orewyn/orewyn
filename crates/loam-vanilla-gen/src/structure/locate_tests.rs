//! `nearest` against what the vanilla server answered to `/locate structure` on seed 12345
//! (`execute positioned <x> 64 <z> run locate structure <id>`), as `<x> <z> <id> <x> <z>`.

use std::sync::Arc;

use super::{Catalog, WorldStructures};
use crate::terrain::TerrainGenerator;

const REFERENCE: &str = include_str!("../../reference/locate.txt");
/// The search radius of the `/locate` command, in placement cells.
const RADIUS: i32 = 100;

#[test]
fn nearest_matches_locate() {
    let dir = super::tests::data_dir();
    let structures = WorldStructures::new(Arc::new(Catalog::load(&dir).expect("catalog")));
    let terrain = TerrainGenerator::new(&dir, 12_345).expect("terrain");
    let mut wrong = Vec::new();
    for line in REFERENCE.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| f[i].parse::<i32>().expect("a number");
        let (from, want) = ([n(0), 64, n(1)], (n(3), n(4)));
        // Far answers and villages take minutes: they need the column cost of the terrain
        // to fall first. `LOAM_STRUCTURES_ALL=1` runs them in a release build.
        let reach = (want.0 - from[0]).abs().max((want.1 - from[2]).abs());
        let near = if cfg!(debug_assertions) {
            from[0] == 0 && reach <= 500 && f[2] != "village_plains"
        } else {
            reach <= 1000
        };
        if !near && std::env::var_os("LOAM_STRUCTURES_ALL").is_none() {
            continue;
        }
        let id = format!("minecraft:{}", f[2]);
        let got = structures
            .nearest(&terrain, &id, from, RADIUS)
            .expect("lookup")
            .map(|p| (p[0], p[2]));
        if got != Some(want) {
            wrong.push(format!("{line}: got {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
