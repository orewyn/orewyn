//! What a plugin causes through `host:blocks/write`: drops, a tree that nobody claims, explosions and lightning,
//! with the events of vanilla's causes, and bone meal, which a wheat that no plugin claims keeps
//! (`cargo xtask plugins` builds the plugins; `cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_plugin_causes_what_vanilla_causes() {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .plugin(package("orewyn_test_causes"))
        .generator("test:flat")
        .physics()
        .player("alice")
        .operator("alice", 2)
        .steps(50)
        .at(5, "alice", Action::Command("setup".into()))
        .at(10, "alice", Action::Command("cause".into()))
        .at(30, "alice", Action::Command("look".into()))
        .assert(|view| {
            // A timer played it, outside any block hook.
            let events = view.log().of_kind("level-event");
            assert!(
                events.iter().any(|e| e.value == "2003 0 at 2,63,4"),
                "{events:?}"
            );
            // What one step tells is in the order of the texts.
            assert_eq!(
                view.messages("alice"),
                [
                    // The explosion of power 17.
                    "a power is 0.01 to 16",
                    // The lightning bolt and the item of the dirt.
                    "bolt true, item true",
                    // The event of the explosion; no tree grew.
                    "grow false, explode true",
                    // The broken dirt and the exploded planks.
                    "minecraft:air",
                    "minecraft:air",
                    // No tree grows from glass.
                    "minecraft:glass",
                    // The explosion that takes no blocks.
                    "minecraft:oak_planks",
                    // No tree grows without a plugin.
                    "minecraft:oak_sapling[stage=0]",
                    // Bone meal on wheat that no plugin claims.
                    "minecraft:wheat[age=0]",
                    // Whether each bone meal and tree grew.
                    "wheat false, oak false, glass false, planks false",
                ]
            );
        });
}

#[test]
fn a_copied_tick_is_due_with_its_source() {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .plugin(package("orewyn_test_causes"))
        .generator("test:flat")
        .physics()
        .player("alice")
        .operator("alice", 2)
        .steps(30)
        .at(5, "alice", Action::Command("repeat".into()))
        .at(8, "alice", Action::Command("copy".into()))
        // Both repeaters still wait, the copy as long as its source.
        .at(12, "alice", Action::Command("repeaters".into()))
        // A step is 3 ticks. The repeater was due 40 ticks after `repeat`, and stays on for 8.
        .at(20, "alice", Action::Command("repeaters".into()))
        .assert(|view| {
            let said = view.messages("alice");
            let waiting = ["2 ticks, same delay true", "powered false", "powered false"];
            let fired = ["2 ticks, same delay true", "powered true", "powered true"];
            let mut expected: Vec<&str> = waiting.into_iter().chain(fired).collect();
            let mut said: Vec<&str> = said.iter().map(AsRef::as_ref).collect();
            // What one step tells is in the order of the texts.
            said.sort_unstable();
            expected.sort_unstable();
            assert_eq!(said, expected);
        });
}
