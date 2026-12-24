//! `chorus_plant`, `end_island` and `end_gateway` against `reference/ChorusIslandReference.java`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use super::{Ctx, Feature};
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::region::{ChunkData, Region, Shared};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};
use crate::vanilla::worldgen::state::Anchors;
use orewyn_shared::world::Dimension;

const MIN_Y: i32 = Dimension::OVERWORLD.min_y;
const HEIGHT: i32 = Dimension::OVERWORLD.height;

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/chorus_island.txt");

/// State IDs by `[y, z, x]`.
type Blocks = BTreeMap<[i32; 3], u32>;

/// The first Y that is air in the column, as the reference program builds it.
fn surface(x: i32, z: i32) -> i32 {
    let h = 60 + (x * 7 + z * 13).rem_euclid(3);
    if (x * 31 + z * 17).rem_euclid(37) == 0 {
        h + 6
    } else {
        h
    }
}

/// The 3 by 3 chunks around the origin: end stone below the surface.
fn synthetic(shared: &Arc<Shared>) -> Region {
    let state = |name: &str| shared.registry.default_state(name).unwrap();
    let (air, stone) = (state("minecraft:air"), state("minecraft:end_stone"));
    let mut region = Region::new(
        Arc::clone(shared),
        0,
        Dimension::OVERWORLD,
        Anchors::OVERWORLD,
    );
    for (cx, cz) in (-1..=1).flat_map(|cx| (-1..=1).map(move |cz| (cx, cz))) {
        let states = (MIN_Y..MIN_Y + HEIGHT)
            .flat_map(|y| (0..256).map(move |i| (cx * 16 + i % 16, y, cz * 16 + i / 16)))
            .map(|(x, y, z)| if y < surface(x, z) { stone } else { air })
            .collect();
        let biomes = ChunkBiomes::new((cx, cz), (MIN_Y, HEIGHT), 0, |_, _, _| {
            Arc::from("minecraft:end_highlands")
        });
        region.insert((cx, cz), ChunkData::new(states, Arc::new(biomes)));
    }
    region
}

/// The origins of the reference program's cases.
fn origins(name: &str) -> Vec<[i32; 3]> {
    let on = |x, z| [x, surface(x, z), z];
    match name {
        "chorus_plant" => vec![
            on(2, 2),
            on(9, 9),
            on(12, 3),
            on(3, 13),
            on(7, 7),
            [4, 80, 4],
        ],
        "end_island" => vec![[8, 70, 8], [3, 55, 12]],
        _ => vec![[8, 70, 8], [2, 61, 2]],
    }
}

/// Every position in the chunks that differs from the synthetic level, or that the reference
/// lists, with its state.
fn changes(region: &Region, base: &Region, listed: &Blocks) -> Blocks {
    let mut out = BTreeMap::new();
    for y in 0..128 {
        for z in -16..32 {
            for x in -16..32 {
                let state = region.get(x, y, z);
                if state != base.get(x, y, z) || listed.contains_key(&[y, z, x]) {
                    out.insert([y, z, x], state);
                }
            }
        }
    }
    out
}

/// The cases of the reference: the header's words and the written positions as `[y, z, x]`.
fn cases() -> Vec<(Vec<&'static str>, Blocks)> {
    let mut cases: Vec<(Vec<&str>, Blocks)> = Vec::new();
    for line in REFERENCE.lines() {
        if let Some(header) = line.strip_prefix("case ") {
            cases.push((header.split(' ').collect(), Blocks::new()));
        } else {
            let n: Vec<i32> = line.split(' ').map(|v| v.parse().unwrap()).collect();
            let blocks = &mut cases.last_mut().unwrap().1;
            blocks.insert([n[1], n[2], n[0]], n[3].cast_unsigned());
        }
    }
    cases
}

#[test]
fn match_vanilla_block_for_block() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("reports/blocks.json").exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    let shared = Arc::new(Shared::load(&dir).unwrap());
    let lib = Library::new(Arc::clone(&shared), WorldgenData::new(&dir));
    let base = synthetic(&shared);
    let cases = cases();
    assert_eq!(cases.len(), 9);
    for (header, expected) in cases {
        let [name, seed, placed, next] = header[..] else {
            panic!("bad header {header:?}");
        };
        let config = json!({"type": name, "exact": true, "exit": [100, 50, 0]});
        let feature = Feature::parse(&lib, &config).unwrap();
        let mut region = synthetic(&shared);
        let mut random = WorldgenRandom::new(seed.parse().unwrap());
        let mut ctx = Ctx {
            region: &mut region,
            random: &mut random,
            lib: &lib,
        };
        let results: String = origins(name)
            .into_iter()
            .map(|o| if feature.place(&mut ctx, o) { '1' } else { '0' })
            .collect();
        assert_eq!(results, placed, "{name} {seed}");
        assert_eq!(
            changes(&region, &base, &expected),
            expected,
            "{name} {seed}"
        );
        assert_eq!(
            random.next_long(),
            next.parse::<i64>().unwrap(),
            "{name} {seed}"
        );
    }
}
