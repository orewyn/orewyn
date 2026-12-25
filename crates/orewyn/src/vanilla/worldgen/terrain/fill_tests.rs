//! Whole chunks against the vanilla `ChunkTerrainBuilder` (`reference/ChunkFillReference.java`):
//! aquifer, ore veins and stone, no carvers.

use crate::vanilla::worldgen::math::java;
use std::fmt::Write;
use std::path::Path;

use super::aquifer::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use super::material::{BlockRule, MaterialContext, MaterialRule, OreVeinRule, SequenceRule};
use super::{Block, ChunkBuffer, NoiseChunk, NoiseColumn, fill_column};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::density::compile;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::volume::Volume;

const REFERENCE: &str = include_str!("../../../../reference/vanilla/chunk_fill.txt");

fn code(block: Block) -> char {
    match block.as_str() {
        "minecraft:air" => 'a',
        "minecraft:water" => 'w',
        "minecraft:lava" => 'l',
        "minecraft:stone" => 's',
        "minecraft:granite" => 'g',
        "minecraft:tuff" => 't',
        "minecraft:copper_ore" => 'c',
        "minecraft:raw_copper_block" => 'C',
        "minecraft:deepslate_iron_ore" => 'i',
        "minecraft:raw_iron_block" => 'I',
        _ => '?',
    }
}

#[test]
// complexity: 22, from before the limit (#1446)
fn filled_chunks_match_vanilla() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let settings = data.read("noise_settings", "overworld").unwrap_or_default();
    let mut checked = 0;
    for line in REFERENCE.lines() {
        let mut fields = line.splitn(4, ' ');
        let mut next = || {
            fields
                .next()
                .and_then(|f| f.parse::<i64>().ok())
                .unwrap_or(0)
        };
        let (seed, cx, cz) = (next(), java::l2i(next()), java::l2i(next()));
        let want = line.splitn(4, ' ').nth(3).unwrap_or("");
        let state = RandomState::new(data.clone(), seed, Anchors::OVERWORLD);
        let volume = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
        let config = Config::from_json(&state, &settings["aquifers"]).expect("config");
        let picker = SeaFluidPicker::new(63, Block::new("minecraft:water"));
        let aquifer = Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            config,
            state.random_factory("minecraft:aquifer"),
            &volume,
            Box::new(picker),
        )));
        let final_density =
            compile(&state, &settings["noise_router"]["final_density"]).expect("df");
        let mut noise = NoiseChunk::new(volume, &final_density, aquifer);
        let ore = |name: &str| -> Box<dyn MaterialRule> {
            let json = data.read("material_rule", name).expect("rule");
            Box::new(OreVeinRule::from_json(&state, &json).expect("ore"))
        };
        let tree = SequenceRule(vec![
            ore("overworld/copper_ore_vein"),
            ore("overworld/iron_ore_vein"),
            Box::new(BlockRule(Block::new("minecraft:stone"))),
        ]);
        let mut ctx = MaterialContext::new();
        ctx.set_chunk(volume);
        let mut rules = tree.compile(&mut ctx);
        let mut chunk = ChunkBuffer::new(-64, 384);
        let mut got = String::new();
        for x in 0..16 {
            for z in 0..16 {
                let mut column = NoiseColumn::new(volume.min_y, volume.size_y);
                noise.prepare_column(x, z, &mut column);
                let (bx, bz) = (volume.block_x(x), volume.block_z(z));
                fill_column(
                    &mut chunk,
                    &column,
                    bx,
                    bz,
                    None,
                    noise.aquifer(),
                    &mut ctx,
                    rules.as_mut(),
                );
                let (mut prev, mut run) = (' ', 0);
                for y in -64..320 {
                    let c = code(chunk.get(bx, y, bz));
                    if c == prev {
                        run += 1;
                    } else {
                        if run > 0 {
                            let _ = write!(got, "{prev}{run}");
                        }
                        (prev, run) = (c, 1);
                    }
                }
                let _ = write!(got, "{prev}{run},");
            }
        }
        assert_eq!(want, got, "{seed} chunk {cx} {cz}");
        checked += 1;
    }
    assert_eq!(checked, 24);
}
