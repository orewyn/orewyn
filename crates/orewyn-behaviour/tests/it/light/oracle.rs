//! The engine against the vanilla light engine on random worlds.
//!
//! `cargo xtask extract-data` runs `crates/orewyn/java/LightOracle.java`, which builds worlds of 3 by 3
//! chunks, lights them with the vanilla engine, and writes blocks and light to
//! `data/vanilla/<version>/light-oracle/`. This test lights the same blocks with Orewyn and
//! compares every block of the middle chunk. It then makes the oracle's block changes one at a
//! time, updates the light after each, and compares again. The scenes are of the overworld, the
//! Nether and the End.

#![allow(clippy::many_single_char_names, reason = "tests fail loudly")]

use orewyn_model::clock::Clock as _;
use std::path::PathBuf;
use std::sync::Arc;

use orewyn_behaviour::light::{LightProps, VanillaLighting};
use orewyn_model::model::lighting::Lighting;
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, Dimension, Formats, Strategy};

struct Scene {
    chunks: Vec<Chunk>,
    sky: Vec<u8>,
    block: Vec<u8>,
    middle: ChunkPos,
    min_y: i32,
    /// Block changes as x, y, z and state, and the light of the middle chunk after all of them.
    changes: Vec<([i32; 3], u32)>,
    sky_after: Vec<u8>,
    block_after: Vec<u8>,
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
    let sections = usize::try_from(dimension.height / 16).unwrap();
    let mut chunks = Vec::new();
    for cz in 0..3 {
        for cx in 0..3 {
            let pos = ChunkPos {
                x: mx - 1 + cx,
                z: mz - 1 + cz,
            };
            let mut chunk = Chunk::empty(pos, dimension, formats, 0, 0);
            for s in 0..sections {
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
    let n = (sections + 2) * 4096;
    let (sky, block) = (b.take(n), b.take(n));
    // Scenes from before the oracle made changes end here: run `cargo xtask extract-data` again.
    let count = if b.0.is_empty() { 0 } else { b.int() };
    let changes = (0..count)
        .map(|_| {
            let pos = [b.int(), b.int(), b.int()];
            (pos, u32::try_from(b.int()).unwrap())
        })
        .collect();
    let after = if count == 0 { 0 } else { n };
    Scene {
        chunks,
        sky,
        block,
        middle: ChunkPos { x: mx, z: mz },
        min_y: dimension.min_y,
        changes,
        sky_after: b.take(after),
        block_after: b.take(after),
    }
}

/// The light of one of the nine chunks, with the others around it.
fn light_of(chunks: &[Chunk], at: usize, lighting: &VanillaLighting) -> Result<ChunkLight, String> {
    let step = |a: usize, b: usize| i8::try_from(a).unwrap() - i8::try_from(b).unwrap();
    let around: Vec<NeighbourRef<'_>> = chunks
        .iter()
        .enumerate()
        .filter_map(|(i, chunk)| {
            let (dx, dz) = (step(i % 3, at % 3), step(i / 3, at / 3));
            (i != at && dx.abs() <= 1 && dz.abs() <= 1).then_some(NeighbourRef { dx, dz, chunk })
        })
        .collect();
    lighting.light_chunk(&chunks[at], &around)
}

/// Makes the changes of the scene one at a time and returns the middle chunk's light.
fn changed(scene: &Scene, lighting: &VanillaLighting) -> Result<ChunkLight, String> {
    let mut chunks = scene.chunks.clone();
    for (at, chunk) in chunks.iter_mut().enumerate() {
        chunk.light = light_of(&scene.chunks, at, lighting)?.into();
    }
    for &([x, y, z], state) in &scene.changes {
        let pos = ChunkPos::of_block(x, z);
        let chunk = chunks.iter_mut().find(|c| c.pos == pos).ok_or("outside")?;
        chunk.set_block(x, y, z, state).ok_or("outside")?;
        let sections = lighting.update(&chunks.iter().collect::<Vec<_>>(), &[[x, y, z]]);
        for s in sections {
            let chunk = chunks
                .iter_mut()
                .find(|c| c.pos == s.chunk)
                .ok_or("outside")?;
            let light = chunk.light.make_mut();
            let layer = if s.sky {
                &mut light.sky
            } else {
                &mut light.block
            };
            layer[s.index] = s.light;
        }
    }
    Ok(chunks.swap_remove(4).light.into_inner())
}

fn compare(scene: &Scene, lighting: &VanillaLighting) -> Result<(), String> {
    let first = light_of(&scene.chunks, 4, lighting)?;
    differences(scene, &first, &scene.sky, &scene.block)?;
    if scene.changes.is_empty() {
        return Ok(());
    }
    let last = changed(scene, lighting)?;
    differences(scene, &last, &scene.sky_after, &scene.block_after)
        .map_err(|e| format!("after the changes: {e}"))
}

fn differences(scene: &Scene, light: &ChunkLight, sky: &[u8], block: &[u8]) -> Result<(), String> {
    let mut shown = 0;
    let mut wrong = 0;
    for (name, layer, expected) in [("sky", &light.sky, sky), ("block", &light.block, block)] {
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
                            scene.min_y - 16 + i32::try_from(s * 16 + y).unwrap(),
                            scene.middle.z * 16 + i32::try_from(z).unwrap(),
                        );
                        eprintln!("{name} light at {bx} {by} {bz}: vanilla {want}, Orewyn {got}");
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
        // The oracle names the scenes of the other dimensions `scene-<n>-nether.bin` and `-end.bin`.
        let name = path.to_string_lossy();
        let dimension = match () {
            () if name.ends_with("-nether.bin") => Dimension::NETHER,
            () if name.ends_with("-end.bin") => Dimension::END,
            () => Dimension::OVERWORLD,
        };
        let scene = read_scene(&std::fs::read(path).unwrap(), dimension);
        let start = orewyn_model::clock::SystemClock.now();
        let result = compare(&scene, &lighting);
        spent += orewyn_model::clock::SystemClock.since(start);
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
