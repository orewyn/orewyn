//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

/// The simulated players send the brand `vanilla` and no channels.
#[test]
fn a_vanilla_client_stays_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .steps(6)
        .at_every_declared_scope()
        .assert(|view| {
            assert!(view.log().of_kind("disconnected").is_empty());
            assert!(view.messages("alice").is_empty());
        });
}

/// Whether the log says that `player` was disconnected with `reason`.
fn kicked(view: &View, player: &str, reason: &str) -> bool {
    view.log()
        .of_kind("disconnected")
        .iter()
        .any(|o| o.subject == player && o.value.contains(reason))
}

#[test]
fn a_cheat_client_is_kicked_and_a_modded_client_stays_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .client("alice", "Meteor Client", &[])
        .client("bob", "fabric", &["fabric:registry/sync"])
        .steps(6)
        .at_every_declared_scope()
        .assert(|view| {
            assert!(
                kicked(view, "alice", "not allowed on this server"),
                "{:?}",
                view.log()
            );
            assert_eq!(view.log().of_kind("disconnected").len(), 1);
        });
}

#[test]
fn the_settings_add_a_marker_and_change_the_message() {
    Scenario::new()
        .plugin_under_test()
        .setting("anticheat:client", "markers", "myhack")
        .setting("anticheat:client", "kick-message", "Bye")
        .player("alice")
        .client("alice", "MyHack 2", &[])
        .steps(6)
        .assert(|view| assert!(kicked(view, "alice", "Bye"), "{:?}", view.log()));
}
