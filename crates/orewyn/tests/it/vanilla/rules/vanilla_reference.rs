//! Compares the rules with what the vanilla classes of 26.4.1 said
//! (`crates/orewyn/java/WorldRulesOracle.java`, ADR-0104).
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use orewyn::vanilla::rules::border::{Border, Status};
use orewyn::vanilla::rules::game_rules::{GameRule, RuleKind};
use orewyn::vanilla::rules::sleep::Sleepers;

fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
}

fn row(rule: GameRule) -> String {
    let (kind, default, min, max) = match rule.kind() {
        RuleKind::Bool { default } => ("boolean", default.to_string(), None, None),
        RuleKind::Int { default, min, max } => (
            "integer",
            default.to_string(),
            Some(min),
            (max != i32::MAX).then_some(max),
        ),
    };
    let bound = |b: Option<i32>| b.map_or_else(|| "-".to_owned(), |v| v.to_string());
    format!(
        "{}\t{}\t{kind}\t{default}\t{}\t{}\t{}",
        rule.id(),
        rule.category().name(),
        bound(min),
        bound(max),
        rule.is_experimental()
    )
}

#[test]
fn the_game_rules_are_vanillas() {
    let vanilla: Vec<String> = rows(include_str!("../../../vanilla/rules/data/gamerules.tsv"))
        .map(|r| r.join("\t"))
        .collect();
    let ours: Vec<String> = GameRule::ALL.into_iter().map(row).collect();
    assert_eq!(ours, vanilla);
}

#[test]
fn the_sleepers_needed_are_vanillas() {
    for r in rows(include_str!("../../../vanilla/rules/data/sleep.tsv")) {
        let sleepers = Sleepers {
            active: r[0].parse().unwrap(),
            ..Sleepers::default()
        };
        let needed: u32 = r[2].parse().unwrap();
        assert_eq!(sleepers.needed(r[1].parse().unwrap()), needed, "{r:?}");
    }
}

fn check(border: &Border, r: &[&str], step: usize) {
    let number = |i: usize| -> f64 { r[i].parse().unwrap() };
    let b = border.bounds();
    let ours = [
        (1, border.size()),
        (2, b.min_x),
        (3, b.max_x),
        (4, b.min_z),
        (5, b.max_z),
        (7, border.lerp_target()),
    ];
    for (i, value) in ours {
        assert!(
            (value - number(i)).abs() < 1e-9,
            "step {step}: column {i} is {value}"
        );
    }
    assert_eq!(border.lerp_time().to_string(), r[6], "step {step}");
    let status = match border.status() {
        Status::Stationary => "STATIONARY",
        Status::Shrinking => "SHRINKING",
        Status::Growing => "GROWING",
    };
    assert_eq!(status, r[8], "step {step}");
    assert!(
        (b.distance(3.5, -2.25) - number(9)).abs() < 1e-9,
        "step {step}"
    );
    assert_eq!(b.contains(7.5, 0.0, 0.0).to_string(), r[10], "step {step}");
}

/// Replays the steps of the oracle and compares after each.
#[test]
fn the_border_moves_as_vanillas() {
    let mut border = Border::default();
    let mut ticks = 0;
    for (step, r) in rows(include_str!("../../../vanilla/rules/data/border.tsv")).enumerate() {
        match r[0] {
            "default" => {}
            "static" => {
                border.set_center(10.5, -4.0);
                border.set_size(64.0);
            }
            "shrink" => border.lerp_size(64.0, 8.0, 7),
            "tick" => {
                if ticks == 8 {
                    border.lerp_size(8.0, 20.0, 3);
                }
                border.tick();
                ticks += 1;
            }
            "edge" => {
                border.set_center(2.999_998_4e7, 0.0);
                border.set_size(1000.0);
            }
            other => panic!("unknown step {other}"),
        }
        check(&border, &r, step);
    }
}
