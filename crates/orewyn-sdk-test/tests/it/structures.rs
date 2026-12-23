//! `host:structures` through the harness: a plugin gets what `/locate structure` answered on
//! the vanilla server, in worlds of three seeds (`cargo xtask plugins` builds the plugin;
//! `cargo xtask extract-data` makes the data).

use std::path::PathBuf;

use orewyn_sdk_test::prelude::*;

/// The answers of the vanilla server, as `<seed> <x> <z> <structure> <x> <z>`.
const SEEDS: &str = include_str!("../../../orewyn-vanilla/reference/locate_seeds.txt");
const SEED_12345: &str = include_str!("../../../orewyn-vanilla/reference/locate.txt");

/// What the plugin searches for: the villages that fit in the 4 open searches, and the
/// stronghold.
const SEARCHED: [&str; 4] = [
    "village_plains",
    "village_desert",
    "village_savanna",
    "stronghold",
];
/// The world of each seed.
const WORLDS: [(&str, i64); 3] = [("a", 12_345), ("b", 1), ("c", -4_172_144_997_902_289_642)];
/// The spot that all searches start at, one that all three recordings have.
const FROM: [&str; 3] = ["a 0 0", "b 0 0", "c 0 0"];

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_structures.wasm")
}

/// The message that the plugin tells for `structure` in the world of `seed`.
fn recorded(world: &str, seed: i64, structure: &str) -> String {
    let wanted = if seed == 12_345 {
        let row = format!("0 0 {structure} ");
        SEED_12345.lines().find_map(|l| l.strip_prefix(&row))
    } else {
        let row = format!("{seed} 0 0 {structure} ");
        SEEDS.lines().find_map(|l| l.strip_prefix(&row))
    };
    // Without a recording the message matches nothing, and the assertion shows it.
    let at = wanted.unwrap_or("not recorded");
    format!("{world} {structure}: {at}")
}

fn scenario() -> Scenario {
    let mut scenario = Scenario::new()
        .plugin(package())
        .worlds(["lobby", "a", "b", "c"])
        .player("alice");
    for (world, seed) in WORLDS {
        scenario = scenario.generated_world(world, "vanilla:overworld", seed);
    }
    scenario
}

#[test]
fn a_plugin_finds_what_locate_finds_on_three_seeds() {
    let list = SEARCHED.join(",");
    let mut scenario = scenario().steps(90);
    // One command for each world, far enough apart for 4 searches to end.
    for (i, at) in FROM.iter().enumerate() {
        let step = 2 + 25 * u64::try_from(i).unwrap_or_default();
        scenario = scenario.at(step, "alice", Action::Command(format!("find {at} {list}")));
    }
    scenario.assert(|view| {
        let mut got = view.messages("alice");
        got.sort_unstable();
        let mut want: Vec<String> = WORLDS
            .iter()
            .flat_map(|(w, seed)| SEARCHED.map(|s| recorded(w, *seed, s)))
            .collect();
        want.sort_unstable();
        assert_eq!(got, want);
    });
}

#[test]
fn a_bad_or_fifth_search_is_refused_and_says_why() {
    let five = "nothing,stronghold,stronghold,stronghold,stronghold";
    scenario()
        .steps(30)
        .at(2, "alice", Action::Command(format!("find a 0 0 {five}")))
        .at(
            3,
            "alice",
            Action::Command("find lobby 0 0 stronghold".into()),
        )
        .assert(|view| {
            let got = view.messages("alice");
            let has = |part: &str| got.iter().any(|m| m.contains(part));
            assert!(
                has("a nothing: no structure `minecraft:nothing`"),
                "{got:?}"
            );
            assert!(has("at most 4 structure searches"), "{got:?}");
            assert!(has("world `orewyn:lobby` has no generator"), "{got:?}");
        });
}
