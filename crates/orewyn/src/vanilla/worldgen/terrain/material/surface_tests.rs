//! The overworld material rules (without ore veins) against the vanilla server
//! (`reference/MaterialReference.java`), over synthetic columns.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use super::{Loader, MaterialContext, SurfaceEnv};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::density::compile;
use crate::vanilla::worldgen::random::java_string_hash;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::terrain::surface::MaterialSystem;
use crate::vanilla::worldgen::terrain::{Block, Cell, NoiseColumn};

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/material.txt");

const BIOMES: [&str; 40] = [
    "plains",
    "desert",
    "badlands",
    "eroded_badlands",
    "wooded_badlands",
    "frozen_ocean",
    "snowy_plains",
    "ice_spikes",
    "stony_shore",
    "windswept_hills",
    "swamp",
    "mangrove_swamp",
    "warm_ocean",
    "beach",
    "snowy_beach",
    "jagged_peaks",
    "stony_peaks",
    "frozen_peaks",
    "snowy_slopes",
    "grove",
    "dripstone_caves",
    "lush_caves",
    "cherry_grove",
    "meadow",
    "river",
    "frozen_river",
    "deep_ocean",
    "taiga",
    "old_growth_pine_taiga",
    "savanna_plateau",
    "windswept_savanna",
    "sunflower_plains",
    "ocean",
    "deep_cold_ocean",
    "lukewarm_ocean",
    "cold_ocean",
    "snowy_taiga",
    "forest",
    "dark_forest",
    "mushroom_fields",
];

fn data() -> Option<WorldgenData> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    dir.exists().then(|| WorldgenData::new(&dir))
}

fn rule_json() -> serde_json::Value {
    serde_json::json!({"type": "minecraft:sequence", "sequence": [
        "minecraft:bedrock_floor",
        {"type": "minecraft:condition", "if_true": {"type": "minecraft:above_preliminary_surface"},
         "then_run": "minecraft:overworld/surface"},
        "minecraft:overworld/underground",
        {"type": "minecraft:block", "result_state": "minecraft:stone"}]})
}

fn column(x: i32, z: i32) -> (i32, NoiseColumn) {
    let h = 40 + (x * 7 + z * 13).rem_euclid(50) + (x * z).rem_euclid(11);
    let mut column = NoiseColumn::new(-64, 384);
    for y in -64..=h.max(62) {
        let index = java::index(y + 64);
        if y <= h {
            let cave = y > -50 && y < h - 3 && (y * 7 + x * 3 + z * 5).rem_euclid(61) < 4;
            if !cave {
                column.cells[index] = Cell::Solid;
                column.top_index_y = java::count(index);
            }
        } else {
            column.cells[index] = Cell::Block(Block::new("minecraft:water"));
            column.top_index_y = java::count(index);
        }
    }
    column.surface_gradient_x = (x * 5 + z).rem_euclid(9) - 4;
    column.surface_gradient_z = (x + z * 3).rem_euclid(9) - 4;
    (h, column)
}

#[test]
fn overworld_material_rules_match_the_server() {
    let Some(data) = data() else {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    };
    let settings = data.read("noise_settings", "overworld").unwrap();
    let mut rows = REFERENCE.lines().peekable();
    for seed in [42_i64, -7] {
        let state = Arc::new(RandomState::new(data.clone(), seed, Anchors::OVERWORLD));
        let surface = compile(&state, &settings["noise_router"]["chunk_surface_level"]).unwrap();
        let env = Arc::new(SurfaceEnv::new(
            Arc::clone(&state),
            MaterialSystem::new(&state, 63).unwrap(),
            Box::new(|x, y, z| {
                let i = ((x >> 3) * 7 + (z >> 3) * 13 + (y >> 5) * 3).rem_euclid(40);
                Arc::from(format!("minecraft:{}", BIOMES[java::index(i)]))
            }),
            Box::new(move |x, z| surface.sample_value(x, 0, z)),
        ));
        for _origin in 0..4 {
            let hook = |_: &str, _: &serde_json::Value| Ok(None);
            let rule = Loader::new(&data, &state, &hook)
                .rule(&rule_json())
                .unwrap();
            let mut ctx = MaterialContext::with_env(Arc::clone(&env));
            let mut eval = rule.compile(&mut ctx);
            for _ in 0..256 {
                check_column(&mut rows, &mut ctx, &mut *eval);
            }
        }
    }
    assert!(rows.next().is_none());
}

fn check_column(
    rows: &mut std::iter::Peekable<std::str::Lines<'_>>,
    ctx: &mut MaterialContext,
    eval: &mut dyn super::RuleEvaluator,
) {
    let line = rows.next().unwrap();
    let f: Vec<&str> = line.split(' ').collect();
    let (x, z): (i32, i32) = (f[1].parse().unwrap(), f[2].parse().unwrap());
    let (h, column) = column(x, z);
    assert_eq!(h.to_string(), f[3], "{line}");
    ctx.update_xz(x, z, column.surface_gradient_x, column.surface_gradient_z);
    let (mut above, mut fluid_height, mut next_ceiling) = (0, i32::MIN, i32::MAX);
    let mut hash = 7_i64;
    for index in (0..=column.top_index_y).rev() {
        let block_y = column.block_y(java::index(index));
        match &column.cells[java::index(index)] {
            Cell::Block(b) if b.is_air() => {
                above = 0;
                fluid_height = i32::MIN;
            }
            Cell::Block(_) => {
                if fluid_height == i32::MIN {
                    fluid_height = block_y + 1;
                }
            }
            Cell::Solid => {
                if index <= next_ceiling {
                    next_ceiling = column.ceiling_below_index(java::index(index));
                }
                above += 1;
                ctx.update_y(above, index - next_ceiling + 1, fluid_height, block_y);
                let code = eval.try_apply(ctx, x, block_y, z).map_or(0, |b| {
                    java_string_hash(b.as_str().split('[').next().unwrap_or_default())
                });
                hash = hash
                    .wrapping_mul(31)
                    .wrapping_add(i64::from(block_y) * 131 + i64::from(code));
            }
        }
    }
    assert_eq!(hash.to_string(), f[4], "{line}");
}
