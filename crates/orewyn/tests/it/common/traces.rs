//! Walks of the vanilla player, which `cargo xtask movement-record` records in
//! `tests/movement`: the world and the moves of a case.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test setup fails loudly"
)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use orewyn_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_world::{BlockRegistry, Chunk, ChunkPos, Status, StatusPlan};
use serde_json::Value;

use super::flat::{Flat, flat, registry};

/// One recorded case.
pub struct Trace {
    blocks: BTreeMap<ChunkPos, Vec<([i32; 3], u32)>>,
    /// Where the player starts.
    pub start: [f64; 3],
    /// The recorded ticks.
    pub moves: Vec<Tick>,
}

/// Where the vanilla player was after one tick, and what it did.
#[derive(Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the keys and states that a recording holds"
)]
pub struct Tick {
    pub pos: [f64; 3],
    pub rot: [f32; 2],
    pub ground: bool,
    pub wall: bool,
    pub sprint: bool,
    pub sneak: bool,
    pub glide: bool,
}

fn directory(kind: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/movement")
        .join(kind)
}

/// The names of the recorded cases.
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory("cases"))
        .unwrap()
        .map(|f| {
            f.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    names.sort();
    names
}

fn read(kind: &str, name: &str) -> Value {
    let path = directory(kind).join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "{} is missing: run `cargo xtask movement-record --accept-eula`",
            path.display()
        )
    });
    serde_json::from_str(&text).unwrap()
}

fn numbers<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}

fn position(v: &Value) -> [i32; 3] {
    std::array::from_fn(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

/// The ID of a state such as `minecraft:ladder[facing=west,waterlogged=false]`.
fn state(registry: &BlockRegistry, text: &str) -> u32 {
    let (name, properties) = text.split_once('[').unwrap_or((text, ""));
    let pairs: Vec<(&str, &str)> = properties
        .trim_end_matches(']')
        .split(',')
        .filter_map(|p| p.split_once('='))
        .collect();
    registry
        .state_id_or_default(name, &pairs)
        .unwrap_or_else(|| panic!("no state {text}"))
}

#[expect(clippy::cast_possible_truncation, reason = "Java wrote a float")]
fn tick(v: &Value) -> Tick {
    let [x, y, z, yaw, pitch] = numbers(v);
    let on = |i: usize| v[i].as_bool().unwrap();
    Tick {
        pos: [x, y, z],
        rot: [yaw as f32, pitch as f32],
        ground: on(5),
        wall: on(6),
        sprint: on(7),
        sneak: on(8),
        glide: on(9),
    }
}

impl Trace {
    /// Reads a case and its recording.
    pub fn read(name: &str) -> Self {
        let case = read("cases", name);
        let registry = registry();
        let mut blocks: BTreeMap<ChunkPos, Vec<_>> = BTreeMap::new();
        for b in case["blocks"].as_array().unwrap() {
            let id = state(&registry, b["state"].as_str().unwrap());
            let from = position(&b["at"]);
            let to = b.get("to").map_or(from, position);
            for x in from[0]..=to[0] {
                for z in from[2]..=to[2] {
                    let chunk = blocks.entry(ChunkPos::of_block(x, z)).or_default();
                    chunk.extend((from[1]..=to[1]).map(|y| ([x, y, z], id)));
                }
            }
        }
        let recording = read("recordings", name);
        Self {
            blocks,
            start: numbers(&case["start"]),
            moves: recording["moves"]
                .as_array()
                .unwrap()
                .iter()
                .map(tick)
                .collect(),
        }
    }
}

/// The world of a trace: its blocks, high over a flat floor.
pub struct Course(Arc<Flat>, BTreeMap<ChunkPos, Vec<([i32; 3], u32)>>);

impl Course {
    /// The world of `trace`.
    pub fn of(trace: &Trace) -> Arc<Self> {
        Arc::new(Self(flat(), trace.blocks.clone()))
    }
}

impl WorldGenerator for Course {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.0.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.0.generate(ctx, chunk, status, near)?;
        for ([x, y, z], state) in self.1.get(&chunk.pos).into_iter().flatten() {
            chunk.set_block(*x, *y, *z, *state);
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}
