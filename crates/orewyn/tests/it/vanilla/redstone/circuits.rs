//! Runs every case of `tests/cases` and compares it, tick by tick, with what the vanilla
//! server did (`tests/recordings`, written by `cargo xtask behaviour-record`).

#![allow(clippy::unwrap_used, clippy::panic, reason = "a test")]

use crate::vanilla::redstone::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use orewyn::vanilla::redstone::{Host, Moving, offset, signal::Wires};
use orewyn_shared::world::BlockPos;
use serde_json::Value;

use common::{Facts, World, registry};

fn pos(v: &Value) -> BlockPos {
    let n = |i: usize| i32::try_from(v[i].as_i64().unwrap()).unwrap();
    BlockPos {
        x: n(0),
        y: n(1),
        z: n(2),
    }
}

/// A host that a case runs on: the in-memory one here, or the kernel's in `kernel.rs`.
pub trait Rig {
    fn parse(&self, text: &str) -> u32;
    fn observe(&mut self, kind: &str, at: BlockPos) -> Value;
    fn place(&mut self, at: BlockPos, state: u32);
    fn set(&mut self, at: BlockPos, state: u32);
    fn use_block(&mut self, at: BlockPos);
    fn entities(&mut self, at: BlockPos, count: u32);
    fn cart(&mut self, at: BlockPos);
    fn step(&mut self);
    /// Shoots an arrow or throws something else from `from` with `motion`.
    fn shoot(&mut self, _arrow: bool, _from: [f64; 3], _motion: [f64; 3]) {
        panic!("this host flies nothing");
    }
    /// Puts stacks, each as slot, item and count, into the container at `at`.
    fn fill(&mut self, _at: BlockPos, _items: &Value) {
        panic!("this host holds no items");
    }
    /// Disables these slots of the crafter at `at`.
    fn disable(&mut self, _at: BlockPos, _slots: &Value) {
        panic!("this host holds no items");
    }
}

impl Rig for World {
    fn parse(&self, text: &str) -> u32 {
        World::parse(self, text)
    }

    fn observe(&mut self, kind: &str, at: BlockPos) -> Value {
        match kind {
            "state" => self.describe(self.state(at)).into(),
            "output" => self.comparator_at(at).into(),
            "signal" => self
                .engine
                .best_neighbor_signal(self, at, Wires::Signal)
                .into(),
            "quasi" => self.engine.has_quasi_signal(self, at).into(),
            "moving" => moving(self.moving(at), |state| self.describe(state)),
            other => panic!("unknown watch {other}"),
        }
    }

    fn place(&mut self, at: BlockPos, state: u32) {
        World::place(self, at, state);
    }

    fn set(&mut self, at: BlockPos, state: u32) {
        World::set(self, at, state);
    }

    fn use_block(&mut self, at: BlockPos) {
        World::use_block(self, at);
    }

    fn entities(&mut self, at: BlockPos, count: u32) {
        World::entities(self, at, count);
    }

    fn cart(&mut self, at: BlockPos) {
        World::cart(self, at);
    }

    fn step(&mut self) {
        World::step(self);
    }
}

/// A moving block as the oracle writes it.
pub fn moving(block: Option<Moving>, describe: impl Fn(u32) -> String) -> Value {
    let Some(m) = block else {
        return Value::Null;
    };
    let facing = format!("{:?}", m.facing).to_lowercase();
    format!(
        "{} {facing} {:.1} extending={} source={}",
        describe(m.state),
        m.previous,
        m.extending,
        m.source
    )
    .into()
}

fn act(w: &mut impl Rig, action: &Value) {
    let at = pos(&action["at"]);
    match action["do"].as_str().unwrap() {
        "set" => w.set(at, w.parse(action["state"].as_str().unwrap())),
        "place" => w.place(at, w.parse(action["state"].as_str().unwrap())),
        "break" => w.set(at, 0),
        "use" => w.use_block(at),
        "enter" => {
            let count = action["count"].as_u64().unwrap_or(1);
            w.entities(at, u32::try_from(count).unwrap());
        }
        "leave" => w.entities(at, 0),
        "cart" => w.cart(at),
        "shoot" => {
            let three =
                |key: &str| [0, 1, 2].map(|i| action[key][i].as_f64().expect("three numbers"));
            let arrow = action["kind"].as_str().is_none_or(|k| k == "arrow");
            w.shoot(arrow, three("from"), three("motion"));
        }
        other => panic!("unknown action {other}"),
    }
}

/// The first difference from the recording, if any. `skip` names watches to leave out.
pub fn run(
    w: &mut impl Rig,
    case: &Value,
    recording: &Value,
    skip: &dyn Fn(&Value) -> bool,
) -> Option<String> {
    for block in case["blocks"].as_array().unwrap() {
        let state = w.parse(block["state"].as_str().unwrap());
        let from = pos(&block["at"]);
        let count = block["count"].as_u64().unwrap_or(1);
        let step =
            block["toward"]
                .as_str()
                .map_or(orewyn::vanilla::redstone::Direction::East, |d| {
                    *orewyn::vanilla::redstone::Direction::ALL
                        .iter()
                        .find(|x| x.name() == d)
                        .unwrap()
                });
        let mut at = from;
        for _ in 0..count {
            w.place(at, state);
            if let Some(items) = block.get("items") {
                w.fill(at, items);
            }
            if let Some(slots) = block.get("disabled") {
                w.disable(at, slots);
            }
            at = offset(at, step);
        }
    }
    let watch = case["watch"].as_array().unwrap();
    let ticks = recording["ticks"].as_array().unwrap();
    assert_eq!(
        ticks.len(),
        usize::try_from(case["ticks"].as_u64().unwrap()).unwrap() + 1,
        "a stale recording"
    );
    for (tick, want) in ticks.iter().enumerate() {
        if tick > 0 {
            for action in case["actions"].as_array().unwrap() {
                if action["tick"].as_u64().unwrap() == tick as u64 - 1 {
                    act(w, action);
                }
            }
            w.step();
        }
        assert_eq!(
            want.as_array().map(Vec::len),
            Some(watch.len()),
            "a stale recording"
        );
        for (i, item) in watch.iter().enumerate() {
            if skip(item) {
                continue;
            }
            let (kind, at) = item.as_object().unwrap().iter().next().unwrap();
            let got = w.observe(kind, pos(at));
            if got != want[i] {
                return Some(format!(
                    "tick {tick}, {item}: got {got}, vanilla {}",
                    want[i]
                ));
            }
        }
    }
    None
}

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/redstone")
}

pub fn read(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_case_fails_when_one_output_differs_on_one_tick() {
    let case = read(&root().join("cases/repeater_delays.json"));
    let mut recording = read(&root().join("recordings/repeater_delays.json"));
    recording["ticks"][7][3] = "another state".into();
    let facts = Facts::from_json(&recording["facts"]);
    let mut w = World::new(Rc::new(registry()), &facts);
    let difference = run(&mut w, &case, &recording, &|_| false).unwrap();
    assert!(difference.starts_with("tick 7, "), "{difference}");
}

#[test]
fn every_case_matches_vanilla() {
    let root = root();
    let mut paths: Vec<PathBuf> = fs::read_dir(root.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    let registry = Rc::new(registry());
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap();
            let recording = read(&root.join("recordings").join(name));
            let facts = Facts::from_json(&recording["facts"]);
            let mut w = World::new(Rc::clone(&registry), &facts);
            // Plain torches and flowers lose their support in `vanilla:blocks`, which the
            // in-memory host does not have; the running world's test watches them.
            let case = read(path);
            let others: Vec<&Value> = case["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["state"] == "minecraft:torch" || b["state"] == "minecraft:poppy")
                .map(|b| &b["at"])
                .collect();
            let skip = |item: &Value| item.get("state").is_some_and(|at| others.contains(&at));
            run(&mut w, &case, &recording, &skip).map(|d| format!("{name:?}: {d}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
