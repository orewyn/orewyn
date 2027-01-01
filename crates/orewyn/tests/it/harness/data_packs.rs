//! A scenario that gives its default world a data pack.

use orewyn::tools::harness::prelude::*;

use super::common::package;

/// An advancement that a player gets for an item of the tag `test:junk`.
const ADVANCEMENT: &str = r##"{
    "criteria": {"has": {"trigger": "minecraft:inventory_changed",
        "conditions": {"items": [{"items": "#test:junk"}]}}},
    "display": {"icon": {"id": "minecraft:dirt"}, "title": "Junk", "description": "Junk"}
}"##;

#[test]
fn a_tag_of_the_data_pack_holds_for_the_player() {
    let tag = r#"{"values":["minecraft:dirt"]}"#;
    Scenario::new()
        .data_pack("data/test/tags/item/junk.json", tag)
        .data_pack("data/test/advancement/junk.json", ADVANCEMENT)
        .arena()
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene give alice 1 minecraft:dirt")
        .steps(6)
        .assert(|view| {
            let got = view.log().of_kind("advancements");
            assert!(
                got.iter().any(|o| o.value.contains("test:junk")),
                "{:?}",
                view.log()
            );
        });
}

#[test]
fn a_file_outside_the_data_pack_is_refused() {
    let Err(message) = Scenario::new().data_pack("../level.dat", "").execute() else {
        panic!("a path that leaves the pack must fail");
    };
    assert!(message.contains("no path inside a pack"), "{message}");
}
