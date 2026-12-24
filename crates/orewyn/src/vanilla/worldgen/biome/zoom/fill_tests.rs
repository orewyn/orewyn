//! `fill_section` against `biome`, block for block.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use super::{ChunkBiomes, obfuscate_seed};

/// A chunk whose noise biomes come from a hash of the quart, with `kinds` different biomes.
fn chunk(cx: i32, cz: i32, min_y: i32, height: i32, kinds: i32) -> ChunkBiomes {
    let names: Vec<Arc<str>> = (0..kinds).map(|k| Arc::from(format!("b{k}"))).collect();
    ChunkBiomes::new(
        (cx, cz),
        (min_y, height),
        obfuscate_seed(7),
        |qx, qy, qz| {
            // Runs of equal biomes along X, so that both the uniform and the mixed path run.
            let h = (qx >> 1)
                .wrapping_mul(31)
                .wrapping_add(qy.wrapping_mul(17))
                .wrapping_add(qz.wrapping_mul(7));
            Arc::clone(&names[h.rem_euclid(kinds) as usize])
        },
    )
}

#[test]
fn a_filled_section_has_the_biome_of_every_block() {
    for (cx, cz, min_y, height, kinds) in [
        (0, 0, -64, 384, 5),
        (-3, 7, -64, 384, 2),
        (1_875_000, -1_875_000, 0, 256, 9),
        (-1, -1, 0, 128, 1),
    ] {
        let biomes = chunk(cx, cz, min_y, height, kinds);
        let values: Vec<usize> = (0..biomes.noise_biomes().len()).collect();
        for y0 in (min_y..min_y + height).step_by(16) {
            let mut out = vec![usize::MAX; 4096];
            biomes.fill_section(y0, &values, &mut out);
            for (i, picked) in out.iter().enumerate() {
                let (x, y, z) = (
                    java::count(i & 15),
                    java::count(i >> 8),
                    java::count((i >> 4) & 15),
                );
                let want = biomes.biome(cx * 16 + x, y0 + y, cz * 16 + z);
                let got = biomes.noise_biomes().get(*picked);
                assert_eq!(
                    got,
                    Some(&want),
                    "chunk {cx} {cz}, block {x} {} {z}",
                    y0 + y
                );
            }
        }
    }
}
