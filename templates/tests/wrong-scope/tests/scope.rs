//! This test is expected to fail: `cargo xtask check` runs it and looks for the message.

use orewyn_sdk_test::prelude::*;

#[test]
fn the_declaration_is_checked_in_every_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .steps(8)
        .at(4, "bob", Action::MoveTo(4000.0, 64.0, 4000.0))
        .at_every_declared_scope()
        .assert(|_| {});
}
