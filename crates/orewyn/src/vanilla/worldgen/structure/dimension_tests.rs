//! The starts of the Nether and the End against the vanilla server's own classes
//! (`reference/StructureReference.java`, its second output).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::tests::{data_dir, number, piece_mismatch};
use super::{Catalog, Start, WorldStructures};
use crate::vanilla::worldgen::stem::Stem;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

const REFERENCE: &str = include_str!("../../../../reference/vanilla/structure_dims.txt");

type Worlds = BTreeMap<(String, i64), (TerrainGenerator, WorldStructures)>;

/// What orewyn makes of one `try` line: `None` where it agrees.
fn mismatch(
    (terrain, structures): &(TerrainGenerator, WorldStructures),
    line: &str,
    listed: &[&str],
) -> Option<String> {
    let f: Vec<&str> = line.split(' ').collect();
    let catalog = structures.catalog();
    let set = catalog.set(&format!("minecraft:{}", f[3])).expect("set");
    let chunk = (number(f[4]), number(f[5]));
    let start = structures.start(terrain, set, chunk).expect("start");
    let id = |s: &Start| catalog.structures[s.structure].id.clone();
    let mine = start.as_ref().map(id);
    let theirs = (f[6] != "-").then(|| format!("minecraft:{}", f[6]));
    if mine != theirs {
        return Some(format!("{line}\n    got {mine:?}"));
    }
    let start = start?;
    let n = |i: usize| number(f[i]);
    if let Some(first) = start.pieces.first() {
        let first = first.bounding_box();
        let got = (first.min, first.max, start.pieces.len());
        let want = (
            [n(10), n(11), n(12)],
            [n(13), n(14), n(15)],
            f[16].parse().expect("count"),
        );
        if got != want {
            return Some(format!("{line}\n    got {got:?}"));
        }
        if listed.is_empty() {
            return None;
        }
        return piece_mismatch(line, &start, listed);
    }
    let point = structures
        .generation_point(terrain, start.structure, chunk)
        .expect("point");
    let want = Some([n(7), n(8), n(9)]);
    (point != want).then(|| format!("{line}\n    got point {point:?}"))
}

/// Every start that the reference tried: the same structure (or none) starts, at the same
/// generation point, and a bastion has the same pieces.
#[test]
fn nether_and_end_starts_match_vanilla() {
    let dir = data_dir();
    let catalog = Arc::new(Catalog::load(&dir).expect("catalog"));
    let lines: Vec<&str> = REFERENCE.lines().collect();
    let mut worlds = Worlds::new();
    let mut checked = BTreeMap::<&str, usize>::new();
    let mut wrong = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        if f[0] != "try" {
            continue;
        }
        let seed: i64 = f[2].parse().expect("seed");
        let world = worlds.entry((f[1].to_owned(), seed)).or_insert_with(|| {
            let stem = if f[1] == "nether" {
                Stem::NETHER
            } else {
                Stem::END
            };
            let terrain = TerrainGenerator::for_stem(&dir, stem, seed).expect("terrain");
            (terrain, WorldStructures::new(Arc::clone(&catalog)))
        });
        let listed: Vec<&str> = lines[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("piece "))
            .copied()
            .collect();
        wrong.extend(mismatch(world, line, &listed));
        *checked.entry(f[6]).or_default() += 1;
    }
    for kind in [
        "bastion_remnant",
        "fortress",
        "nether_fossil",
        "ruined_portal_nether",
        "end_city",
    ] {
        assert!(checked.contains_key(kind), "no {kind} in {checked:?}");
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(30)].join("\n")
    );
}
