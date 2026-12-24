//! Runs every case of `tests/cases` and compares it, tick by tick, with what the vanilla
//! server did (`tests/recordings`, written by `cargo xtask behaviour-record`).

#![allow(clippy::unwrap_used, clippy::panic, reason = "a test")]

use crate::vanilla::redstone::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use orewyn::vanilla::redstone::{Host, offset, signal::Wires};
use orewyn_shared::world::{BlockPos, BlockRegistry};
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
                .map_or(orewyn::vanilla::redstone::Direction::East, |d| {
                    *orewyn::vanilla::redstone::Direction::ALL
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
        assert_eq!(
            want.as_array().map(Vec::len),
            Some(watch.len()),
            "a stale recording"
        );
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

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/redstone")
}

fn read(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_case_fails_when_one_output_differs_on_one_tick() {
    let case = read(&root().join("cases/repeater_delays.json"));
    let mut recording = read(&root().join("recordings/repeater_delays.json"));
    recording["ticks"][7][3] = "another state".into();
    let difference = run(&Rc::new(registry()), &case, &recording).unwrap();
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
            run(&registry, &read(path), &recording).map(|d| format!("{name:?}: {d}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
