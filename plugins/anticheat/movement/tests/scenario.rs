//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

/// The spawn of the default world is 0.5, 64, 0.5.
#[test]
fn a_teleport_is_set_back_and_a_short_move_is_not_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .steps(12)
        .at(3, "alice", Action::MoveTo(1000.5, 64.0, 0.5))
        .at(3, "bob", Action::MoveTo(3.5, 64.0, 0.5))
        .at(6, "bob", Action::MoveTo(6.5, 64.0, 2.5))
        .at_every_declared_scope()
        .assert(|view| {
            let alice = view.messages("alice");
            assert_eq!(alice.len(), 1, "{alice:?}");
            assert!(alice[0].contains("speed check"), "{alice:?}");
            assert!(alice[0].contains("1000.0 blocks"), "{alice:?}");
            let back: Vec<&str> = view
                .log()
                .of_kind("teleport")
                .into_iter()
                .filter(|o| o.subject == "alice")
                .map(|o| o.value.as_str())
                .collect();
            assert_eq!(back.len(), 1, "{back:?}");
            assert!(back[0].starts_with("0.5,64.0,0.5"), "{back:?}");
            assert!(view.messages("bob").is_empty());
            assert!(
                view.log()
                    .of_kind("teleport")
                    .iter()
                    .all(|o| o.subject != "bob")
            );
        });
}

/// `test:harness` teleports each player who joins from the spawn to
/// 3.5, 70, -2.5, more than the limit set here, and reports x a second later.
#[test]
fn a_teleport_by_another_plugin_is_kept_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .plugin(harness_package())
        .setting("anticheat:movement", "max-flying", "5")
        .player("alice")
        .steps(12)
        .at_every_declared_scope()
        .assert(|view| {
            assert_eq!(view.messages("alice"), ["x 3.5"]);
        });
}

/// Each jump is set back and confirmed, so the next one counts.
#[test]
fn a_repeat_offender_is_kicked_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .setting("anticheat:movement", "kick-after", "2")
        .player("alice")
        .steps(12)
        .at(3, "alice", Action::MoveTo(1000.5, 64.0, 0.5))
        .at(6, "alice", Action::MoveTo(2000.5, 64.0, 0.5))
        .at_every_declared_scope()
        .assert(|view| {
            let log = view.log();
            let kicks = log.of_kind("disconnected");
            assert_eq!(kicks.len(), 1, "{log:?}");
            assert!(kicks[0].value.contains("speed check"), "{log:?}");
        });
}

/// The harness's own test plugin, which `cargo xtask plugins` builds.
fn harness_package() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/packages/orewyn_test_harness.wasm")
}
