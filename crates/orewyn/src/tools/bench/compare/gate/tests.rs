use super::*;
use crate::tools::bench::compare::report::{Row, Side};

fn floors(floor: f64) -> Floors {
    Floors {
        target: 2.0,
        stretch: 5.0,
        floors: BTreeMap::from([("cold-start-s".to_owned(), floor)]),
    }
}

/// Vanilla costs `vanilla`, orewyn costs 1 in each of three rounds.
fn measured(vanilla: [f64; 3]) -> Comparison {
    let mut c = Comparison {
        view_distance: 8,
        players: 1,
        heap: "2G".into(),
        server_cores: None,
        rows: BTreeMap::<String, Row>::new(),
    };
    for v in vanilla {
        c.add(Side::Vanilla, "cold-start-s", v);
        c.add(Side::Orewyn, "cold-start-s", 1.0);
        c.add(Side::Vanilla, "view-chunks", v);
        c.add(Side::Orewyn, "view-chunks", 1.0);
    }
    c
}

#[test]
fn the_median_ratio_is_judged_and_counts_are_not() {
    let verdict = floors(2.5).judge(&measured([3.0, 100.0, 1.0]), false);
    assert!(verdict.passed());
    assert_eq!(verdict.standing, ["cold-start-s: 3.00x, meets the target"]);
}

#[test]
fn a_ratio_below_its_floor_fails() {
    let verdict = floors(4.0).judge(&measured([3.0; 3]), false);
    assert!(!verdict.passed());
}

#[test]
fn a_floor_without_a_sample_fails() {
    let mut f = floors(1.0);
    f.floors.insert("flight-s".into(), 1.0);
    let verdict = f.judge(&measured([3.0; 3]), false);
    assert_eq!(verdict.below_floor, ["flight-s: not measured"]);
}

#[test]
fn the_target_fails_only_when_required() {
    let c = measured([1.5; 3]);
    assert!(floors(1.0).judge(&c, false).passed());
    assert!(!floors(1.0).judge(&c, true).passed());
}

#[test]
fn the_committed_file_parses() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/compare.toml");
    let floors = Floors::load(path.as_ref()).unwrap();
    assert!(floors.target >= 2.0 && floors.stretch >= floors.target);
}
