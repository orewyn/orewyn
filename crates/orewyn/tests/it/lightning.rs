//! What lightning does, replayed from what the vanilla server did with the cases of
//! `tests/vanilla/lightning` (issue #878).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod advancements;
mod mobs;
mod plugins;
mod rides;
mod rods;
mod struck;

use std::fs;

use serde_json::Value;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vanilla/lightning");

/// The cases of a file, each with what vanilla did.
fn cases(file: &str) -> Vec<(Value, Value)> {
    let read = |part: &str| -> Value {
        let text = fs::read_to_string(format!("{DIR}/{part}/{file}.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let (specs, recorded) = (read("cases"), read("recordings"));
    let specs = specs.as_array().unwrap();
    let recorded = recorded["cases"].as_array().unwrap();
    assert_eq!(
        specs.len(),
        recorded.len(),
        "the {file} recording does not match its cases"
    );
    let pairs = specs.iter().zip(recorded);
    pairs
        .map(|(s, r)| {
            assert_eq!(
                s["name"], r["name"],
                "the {file} recording does not match its cases"
            );
            (s.clone(), r.clone())
        })
        .collect()
}

fn position(v: &Value) -> [i32; 3] {
    [0, 1, 2].map(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().unwrap()
}
