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

use orewyn_shared::world::physics::{BlockReader, Keys};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, Status, StatusPlan};
use serde_json::Value;

use super::flat::{Flat, flat, registry};

/// One recorded case.
pub struct Trace {
    blocks: BTreeMap<ChunkPos, Vec<([i32; 3], u32)>>,
    /// Where the player starts.
    pub start: [f64; 3],
    /// The recorded ticks.
    pub moves: Vec<Tick>,
    /// What steered each of those ticks.
    pub steering: Vec<Steering>,
    /// The player wears an elytra.
    pub elytra: bool,
    /// The player starts in creative flight.
    pub fly: bool,
}

/// The keys of one tick and how the player looked in it.
#[derive(Clone, Copy)]
pub struct Steering {
    pub keys: Keys,
    pub rot: [f32; 2],
}

/// The keys and looks of a case, tick by tick, as `MovementOracle` holds them.
#[expect(clippy::cast_possible_truncation, reason = "Java reads a float")]
fn steering(parts: &Value) -> Vec<Steering> {
    let mut rot = [0.0_f32; 2];
    let mut out = Vec::new();
    for part in parts.as_array().unwrap() {
        let held: Vec<&str> = part["hold"].as_str().unwrap().split(' ').collect();
        let on = |key: &str| held.contains(&key);
        let keys = Keys {
            forward: on("forward"),
            back: on("back"),
            left: on("left"),
            right: on("right"),
            jump: on("jump"),
            sneak: on("sneak"),
            sprint: on("sprint"),
            use_item: on("use"),
        };
        let pair = |name: &str| part.get(name).map(numbers::<2>);
        for tick in 0..part["ticks"].as_u64().unwrap() {
            if let Some([yaw, pitch]) = pair("look").filter(|_| tick == 0) {
                rot = [yaw as f32, pitch as f32];
            }
            if let Some([yaw, pitch]) = pair("turn") {
                rot[0] += yaw as f32;
                rot[1] = (rot[1] + pitch as f32).clamp(-90.0, 90.0);
            }
            out.push(Steering { keys, rot });
        }
    }
    out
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
            steering: steering(&case["keys"]),
            elytra: case.get("elytra").is_some(),
            fly: case.get("fly").is_some(),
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

/// The blocks of a trace alone, for physics without an instance.
pub struct Blocks(BTreeMap<[i32; 3], u32>);

impl Blocks {
    pub fn of(trace: &Trace) -> Self {
        Self(trace.blocks.values().flatten().copied().collect())
    }
}

impl BlockReader for Blocks {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.get(&[x, y, z]).copied()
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
