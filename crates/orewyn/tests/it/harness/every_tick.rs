//! A scenario whose steps are one tick each.

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_look_at_a_moving_block_gives_what_the_client_is_told() {
    Scenario::new()
        .every_tick()
        .arena()
        .package_under_test(package("orewyn_test_causes"))
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(
            1,
            "scene fill orewyn:world 2 64 2 2 64 2 minecraft:moving_piston[facing=east]",
        )
        .observe_block_entity(2, "alice", 2, 64, 2)
        .console(2, "carry")
        .observe_block_entity(3, "alice", 2, 64, 2)
        .observe_block(3, "alice", 2, 64, 2)
        .console(3, "scene fill orewyn:world 2 64 2 2 64 2 minecraft:stone")
        .observe_block_entity(4, "alice", 2, 64, 2)
        .steps(5)
        .assert(|view| {
            let seen: Vec<(u64, String)> = (view.log().of_kind("block-entity").into_iter())
                .map(|o| (o.step, o.value.clone()))
                .collect();
            let [(2, before), (3, moving), (4, after)] = seen.as_slice() else {
                panic!("{seen:?}");
            };
            // Nothing was told, then the moved block, then another block took its place.
            assert_eq!(before, "2,64,2 none");
            assert!(moving.starts_with("2,64,2 piston "), "{moving}");
            for part in ["minecraft:stone", "facing:5", "extending:1b", "source:0b"] {
                assert!(moving.contains(part), "{part}: {moving}");
            }
            assert_eq!(after, "2,64,2 none");
            assert_eq!(
                view.blocks("alice"),
                ["2,64,2 minecraft:moving_piston[facing=east,type=normal]"]
            );
            assert_eq!(view.block_entities("alice").len(), 3);
        });
}

#[test]
fn a_player_who_joins_on_one_tick_cannot_act_on_the_next() {
    let failed = Scenario::new()
        .every_tick()
        .at(3, "carol", Action::Join)
        .at(4, "carol", Action::Swing)
        .execute()
        .err()
        .unwrap_or_default();
    assert!(failed.contains("still joins"), "{failed}");
}

/// Joining, leaving and a restart work on single ticks too.
#[test]
fn a_player_leaves_joins_and_the_instance_restarts_on_single_ticks() {
    Scenario::new()
        .every_tick()
        .arena()
        .player("alice")
        .at(2, "alice", Action::Leave)
        .at(3, "alice", Action::Join)
        .observe_block(5, "alice", 0, 63, 0)
        .restart_at(7)
        .observe_block(9, "alice", 0, 63, 0)
        .steps(10)
        .assert(|view| {
            assert_eq!(view.blocks("alice").len(), 2, "{:?}", view.log());
        });
}
