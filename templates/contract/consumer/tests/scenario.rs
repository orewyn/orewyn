//! Scenario tests: `cargo orewyn test` builds both packages, then runs these.

use orewyn_sdk_test::prelude::*;

#[test]
fn the_motd_comes_from_the_provider() {
    Scenario::new()
        .plugin_under_test()
        .sibling("template-name-provider")
        .player("alice")
        .steps(6)
        .status_at(4)
        .assert(|view| {
            let motd = &view.statuses()[0].value;
            assert!(motd.contains("Hello, server list!"), "{motd}");
        });
}

#[test]
fn without_the_provider_the_consumer_falls_back() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(4)
        .assert(|view| {
            let motd = &view.statuses()[0].value;
            assert!(motd.contains("no greeter"), "{motd}");
        });
}
