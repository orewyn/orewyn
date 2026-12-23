//! The engine against the vanilla light engine on random worlds.
//!
//! `cargo xtask extract-data` runs `xtask/java/LightOracle.java`, which builds worlds of 3 by 3
//! chunks, lights them with the vanilla engine, and writes blocks and light to
//! `data/vanilla/<version>/light-oracle/`. This test lights the same blocks with orewyn and
//! compares every block of the middle chunk.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::many_single_char_names,
    reason = "tests fail loudly"
)]

use std::path::PathBuf;
use std::sync::Arc;

use orewyn_vanilla::light::{LightProps, VanillaLighting};
use orewyn_world::provider::NeighbourRef;
use orewyn_world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

const SECTIONS: usize = 24;

struct Scene {
    chunks: Vec<Chunk>,
    sky: Vec<u8>,
    block: Vec<u8>,
    middle: ChunkPos,
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn int(&mut self) -> i32 {
        let (head, rest) = self.0.split_at(4);
        self.0 = rest;
        i32::from_be_bytes(head.try_into().unwrap())
    }
    fn take(&mut self, n: usize) -> Vec<u8> {
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head.to_vec()
    }
}

fn read_scene(bytes: &[u8], dimension: Dimension) -> Scene {
    let mut b = Bytes(bytes);
    let (mx, mz) = (b.int(), b.int());
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 16 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let mut chunks = Vec::new();
    for cz in 0..3 {
        for cx in 0..3 {
            let pos = ChunkPos {
                x: mx - 1 + cx,
                z: mz - 1 + cz,
            };
            let mut chunk = Chunk::empty(pos, dimension, formats, 0, 0);
            for s in 0..SECTIONS {
                for i in 0..4096usize {
                    let id = b.int();
                    if id != 0 {
                        let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                        chunk.sections[s].set_block(x, y, z, u32::try_from(id).unwrap());
                    }
                }
            }
            chunks.push(chunk);
        }
    }
    let n = (SECTIONS + 2) * 4096;
    Scene {
        chunks,
        sky: b.take(n),
        block: b.take(n),
        middle: ChunkPos { x: mx, z: mz },
    }
}

fn compare(scene: &Scene, lighting: &VanillaLighting) -> Result<(), String> {
    let middle = &scene.chunks[4];
    let around: Vec<NeighbourRef<'_>> = scene
        .chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 4)
        .map(|(i, chunk)| NeighbourRef {
            dx: i8::try_from(i % 3).unwrap() - 1,
            dz: i8::try_from(i / 3).unwrap() - 1,
            chunk,
        })
        .collect();
    let light = lighting.light_chunk(middle, &around)?;
    let mut shown = 0;
    let mut wrong = 0;
    for (name, layer, expected) in [
        ("sky", &light.sky, &scene.sky),
        ("block", &light.block, &scene.block),
    ] {
        for (s, section) in layer.iter().enumerate() {
            for i in 0..4096 {
                let (x, y, z) = (i & 15, i >> 8, (i >> 4) & 15);
                let got = section.get(x, y, z).unwrap();
                let want = expected[s * 4096 + i];
                if got != want {
                    wrong += 1;
                    if shown < 8 {
                        shown += 1;
                        let (bx, by, bz) = (
                            scene.middle.x * 16 + i32::try_from(x).unwrap(),
                            -80 + i32::try_from(s * 16 + y).unwrap(),
                            scene.middle.z * 16 + i32::try_from(z).unwrap(),
                        );
                        eprintln!("{name} light at {bx} {by} {bz}: vanilla {want}, orewyn {got}");
                    }
                }
            }
        }
    }
    if wrong == 0 {
        Ok(())
    } else {
        Err(format!("{wrong} blocks differ"))
    }
}

#[test]
fn orewyn_lights_random_worlds_like_vanilla() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let version = std::fs::read_dir(&root)
        .ok()
        .and_then(|d| d.filter_map(Result::ok).find(|e| e.path().is_dir()));
    let Some(version) = version else {
        eprintln!("note: no vanilla data; run `cargo xtask extract-data`");
        return;
    };
    let props = std::fs::read_to_string(version.path().join("reports/light.json")).unwrap();
    let lighting = VanillaLighting::new(Arc::new(LightProps::from_report(&props).unwrap()));
    let dir = version.path().join("light-oracle");
    let Ok(files) = std::fs::read_dir(&dir) else {
        eprintln!(
            "note: no oracle scenes in {}; run `cargo xtask extract-data`",
            dir.display()
        );
        return;
    };
    let mut paths: Vec<_> = files.map(|f| f.unwrap().path()).collect();
    paths.sort();
    let mut failures = Vec::new();
    let mut spent = std::time::Duration::ZERO;
    for path in &paths {
        // The oracle names the scenes of a dimension without sky light `scene-<n>-nosky.bin`.
        let dimension = Dimension {
            sky_light: !path.to_string_lossy().ends_with("-nosky.bin"),
            ..Dimension::OVERWORLD
        };
        let scene = read_scene(&std::fs::read(path).unwrap(), dimension);
        let start = std::time::Instant::now();
        let result = compare(&scene, &lighting);
        spent += start.elapsed();
        if let Err(e) = result {
            failures.push(format!("{}: {e}", path.display()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    eprintln!(
        "{} scenes match the vanilla light engine; {:?} for each scene, comparison included",
        paths.len(),
        spent / u32::try_from(paths.len()).unwrap_or(1)
    );
}
