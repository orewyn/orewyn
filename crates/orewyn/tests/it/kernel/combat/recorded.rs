//! The combat rules fight as vanilla did: the same health and absorption after each hit, bit
//! for bit. Cases and recordings are in `tests/vanilla/combat`;
//! writes the recordings.

use std::fs;
use std::path::Path;

use serde_json::Value;

use orewyn::kernel::combat::{Difficulty, Living};

use super::data;

mod fight;

fn read(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

/// Health and absorption, with the bits that a comparison looks at.
fn bits(health: f32, absorption: f32) -> (u32, u32) {
    (health.to_bits(), absorption.to_bits())
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a float written as the shortest decimal"
)]
fn float(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}

fn difficulty(name: Option<&str>) -> Difficulty {
    match name.unwrap_or("normal") {
        "peaceful" => Difficulty::Peaceful,
        "easy" => Difficulty::Easy,
        "normal" => Difficulty::Normal,
        "hard" => Difficulty::Hard,
        other => panic!("unknown difficulty {other}"),
    }
}

/// The first hit of a fight that differs from the recording.
fn differs(case: &Value, seen: &[Value]) -> Option<String> {
    let mut fight = fight::Fight::new(case);
    let hits = case["hits"].as_array().unwrap();
    assert_eq!(hits.len(), seen.len());
    for (n, (hit, seen)) in hits.iter().zip(seen).enumerate() {
        fight.hit(data(), hit);
        let state = |l: &Living| bits(l.health, l.absorption);
        let want = bits(float(&seen["health"]), float(&seen["absorption"]));
        if state(&fight.victim) != want {
            let got = (fight.victim.health, fight.victim.absorption);
            return Some(format!("hit {n}: {got:?}, vanilla {seen}"));
        }
        let others = seen["others"].as_array().map_or(&[][..], Vec::as_slice);
        assert_eq!(others.len(), fight.others.len());
        for (other, want) in fight.others.iter().zip(others) {
            if other.body.health.to_bits() != float(want).to_bits() {
                let got = other.body.health;
                return Some(format!("hit {n}, bystander: {got}, vanilla {seen}"));
            }
        }
    }
    None
}

#[test]
fn every_fight_leaves_the_vanilla_health() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/combat");
    let mut names: Vec<_> = fs::read_dir(dir.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    let mut wrong = Vec::new();
    for name in names {
        let file = name.to_string_lossy();
        let cases = read(&dir.join("cases").join(&name));
        let recording = read(&dir.join("recordings").join(&name));
        let cases = cases["fights"].as_array().unwrap();
        let seen = recording["fights"].as_array().unwrap();
        assert_eq!(
            cases.len(),
            seen.len(),
            "{file}: does not match its recording"
        );
        for (case, seen) in cases.iter().zip(seen) {
            assert_eq!(case, &seen["spec"], "{file}: does not match its recording");
            if let Some(why) = differs(case, seen["hits"].as_array().unwrap()) {
                wrong.push(format!("{file}, {}: {why}", case["name"]));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
