//! Runs every case of `tests/cases` and compares it, tick by tick, with what the vanilla
//! server did (`tests/recordings`, written by `cargo xtask behaviour-record`).

#![allow(clippy::unwrap_used, clippy::panic, reason = "a test")]

use crate::common;

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use orewyn_vanilla::redstone::{Host, offset, signal::Wires};
use orewyn_world::{BlockPos, BlockRegistry};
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

fn observe(w: &World, watch: &Value) -> Value {
    let (kind, at) = watch.as_object().unwrap().iter().next().unwrap();
    let at = pos(at);
    match kind.as_str() {
        "state" => w.describe(w.state(at)).into(),
        "output" => w.comparator_at(at).into(),
        "signal" => w.engine.best_neighbor_signal(w, at, Wires::Signal).into(),
        "quasi" => w.engine.has_quasi_signal(w, at).into(),
        other => panic!("unknown watch {other}"),
    }
}

fn act(w: &mut World, action: &Value) {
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
        other => panic!("unknown action {other}"),
    }
}

/// The first difference from the recording, if any.
fn run(registry: &Rc<BlockRegistry>, case: &Value, recording: &Value) -> Option<String> {
    let facts = Facts::from_json(&recording["facts"]);
    let mut w = World::new(Rc::clone(registry), &facts);
    for block in case["blocks"].as_array().unwrap() {
        let state = w.parse(block["state"].as_str().unwrap());
        let from = pos(&block["at"]);
        let count = block["count"].as_u64().unwrap_or(1);
        let step =
            block["toward"]
                .as_str()
                .map_or(orewyn_vanilla::redstone::Direction::East, |d| {
                    *orewyn_vanilla::redstone::Direction::ALL
                        .iter()
                        .find(|x| x.name() == d)
                        .unwrap()
                });
        let mut at = from;
        for _ in 0..count {
            w.place(at, state);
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
                    act(&mut w, action);
                }
            }
            w.step();
        }
        for (i, item) in watch.iter().enumerate() {
            let got = observe(&w, item);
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

#[test]
fn every_case_matches_vanilla() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/redstone");
    let mut paths: Vec<PathBuf> = fs::read_dir(root.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    let registry = Rc::new(registry());
    let read = |p: &PathBuf| -> Value {
        serde_json::from_str(&fs::read_to_string(p).unwrap_or_else(|e| panic!("{p:?}: {e}")))
            .unwrap()
    };
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap();
            let recording = read(&root.join("recordings").join(name));
            run(&registry, &read(path), &recording).map(|d| format!("{name:?}: {d}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
