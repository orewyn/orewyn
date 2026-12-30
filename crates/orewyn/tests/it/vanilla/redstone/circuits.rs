//! Runs every case of `tests/cases` and compares it, tick by tick, with what the vanilla
//! server did (`tests/recordings`).

use crate::vanilla::redstone::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use orewyn::vanilla::redstone::{Moving, offset};
use orewyn_shared::world::BlockPos;
use serde_json::Value;

use super::actions::act;
use super::rig::Rig;
use common::{Facts, World, registry};

pub fn pos(v: &Value) -> BlockPos {
    let n = |i: usize| i32::try_from(v[i].as_i64().unwrap()).unwrap();
    BlockPos {
        x: n(0),
        y: n(1),
        z: n(2),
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

/// Places the blocks of a case, each as often as its count says, with what they hold.
fn lay(w: &mut impl Rig, case: &Value) {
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
            if let Some(pages) = block.get("pages") {
                w.shelve(at, pages.as_u64().unwrap());
            }
            if let Some(slots) = block.get("disabled") {
                w.disable(at, slots);
            }
            at = offset(at, step);
        }
    }
}

/// The first watch of a tick that shows other than `want`, if any.
fn differs(
    w: &mut impl Rig,
    watch: &[Value],
    want: &Value,
    skip: &dyn Fn(&Value) -> bool,
) -> Option<String> {
    for (i, item) in watch.iter().enumerate() {
        if skip(item) {
            continue;
        }
        let (kind, at) = item.as_object().unwrap().iter().next().unwrap();
        let got = match at.as_u64() {
            Some(number) if kind == "cart_slots" => w.cart_slots(usize::try_from(number).unwrap()),
            _ => w.observe(kind, pos(at)),
        };
        if got != want[i] {
            return Some(format!("{item}: got {got}, vanilla {}", want[i]));
        }
    }
    None
}

/// The first difference from the recording, if any. `skip` names watches to leave out.
pub fn run(
    w: &mut impl Rig,
    case: &Value,
    recording: &Value,
    skip: &dyn Fn(&Value) -> bool,
) -> Option<String> {
    lay(w, case);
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
        if let Some(difference) = differs(w, watch, want, skip) {
            return Some(format!("tick {tick}, {difference}"));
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
        // A lectern's book lives in its block entity, which only the running world has.
        .filter(|path| {
            let case = read(path);
            let blocks = case["blocks"].as_array().unwrap();
            blocks.iter().all(|b| b.get("pages").is_none())
        })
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
