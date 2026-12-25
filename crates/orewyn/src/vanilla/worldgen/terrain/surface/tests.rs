//! The surface system and extensions against the vanilla server (`reference/SurfaceReference.java`).

use super::{BlockColumn, MaterialSystem, SurfaceExtensions};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::terrain::{Block, Cell, NoiseColumn};

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/surface.txt");

fn state(seed: i64) -> Option<RandomState> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    dir.exists()
        .then(|| RandomState::new(WorldgenData::new(&dir), seed, Anchors::OVERWORLD))
}

fn code(block: Block) -> i64 {
    match block.as_str() {
        s if block.is_air() && s.starts_with("minecraft:") => 0,
        "minecraft:water" => 1,
        "minecraft:stone" => 2,
        "minecraft:packed_ice" => 3,
        "minecraft:snow_block" => 4,
        _ => 8,
    }
}

fn hash(codes: impl Iterator<Item = i64>) -> i64 {
    codes.fold(7_i64, |h, c| h.wrapping_mul(31).wrapping_add(c))
}

struct Blocks(Vec<Block>);

impl BlockColumn for Blocks {
    fn get_block(&self, y: i32) -> Block {
        let k = y + 64;
        if (0..384).contains(&k) {
            self.0[java::index(k)]
        } else {
            Block::air()
        }
    }

    fn set_block(&mut self, y: i32, block: Block) {
        self.0[java::index(y + 64)] = block;
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "one pass over the reference file")]
// complexity: 31, from before the limit (#1446)
fn surface_system_and_extensions_match_the_server() {
    let (Some(s42), Some(s7)) = (state(42), state(-7)) else {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    };
    let mut counts = [0; 3];
    for line in REFERENCE.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        if f[0] == "temp" {
            continue;
        }
        let state = if f[0] == "42" { &s42 } else { &s7 };
        let (system, ext) = (
            MaterialSystem::new(state, 63).unwrap(),
            SurfaceExtensions::new(state, 63).unwrap(),
        );
        let int = |i: usize| f[i].parse::<i32>().unwrap();
        match f[1] {
            "system" => {
                let (x, z) = (int(2), int(3));
                assert_eq!(system.surface_depth(x, z), int(4), "{line}");
                let bits: i64 = f[5].parse().unwrap();
                assert_eq!(
                    system.surface_secondary(x, z).to_bits().cast_signed(),
                    bits,
                    "{line}"
                );
                for (k, name) in f[6..].iter().enumerate() {
                    let y = -64 + 23 * java::count(k);
                    let want = name.trim_start_matches("block.minecraft.");
                    assert_eq!(
                        system.band(x, y, z).as_str(),
                        format!("minecraft:{want}"),
                        "{line}"
                    );
                }
                counts[0] += 1;
            }
            "badlands" => {
                let (x, z, h) = (int(2), int(3), int(4));
                let mut column = NoiseColumn::new(-64, 384);
                for y in -64..=h {
                    column.cells[java::index(y + 64)] = Cell::Solid;
                    column.top_index_y = y + 64;
                }
                if h < 62 {
                    for y in h + 1..=62 {
                        column.cells[java::index(y + 64)] =
                            Cell::Block(Block::new("minecraft:water"));
                        column.top_index_y = y + 64;
                    }
                }
                ext.extend_eroded_badlands(&mut column, x, z);
                let codes = (-64..320).map(|y| match &column.cells[java::index(y + 64)] {
                    Cell::Solid => 9,
                    Cell::Block(b) => code(*b),
                });
                assert_eq!(hash(codes).to_string(), f[5], "{line}");
                assert_eq!(column.top_index_y.to_string(), f[6], "{line}");
                counts[1] += 1;
            }
            _ => {
                let (x, z, h) = (int(3), int(4), int(5));
                let melt = f[6] == "true";
                let mut blocks = Blocks(
                    (-64..320)
                        .map(|y| {
                            Block::new(if y <= h {
                                "minecraft:stone"
                            } else if y < 63 {
                                "minecraft:water"
                            } else {
                                "minecraft:air"
                            })
                        })
                        .collect(),
                );
                ext.extend_frozen_ocean(h - 6, || melt, &mut blocks, x, z, 64);
                assert_eq!(
                    hash(blocks.0.iter().copied().map(code)).to_string(),
                    f[7],
                    "{line}"
                );
                counts[2] += 1;
            }
        }
    }
    assert_eq!(counts, [80, 600, 1200]);
}
