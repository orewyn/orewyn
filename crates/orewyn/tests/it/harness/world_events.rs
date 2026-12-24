//! World and chunk events and plugin chunk tickets (ADR i0521) through the harness.

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_kept_chunk_and_a_loaded_world_are_heard_once_at_every_scope() {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .package_under_test(package("orewyn_test_chunks"))
        .generator("test:flat")
        .player("alice")
        .steps(40)
        .at_every_declared_scope()
        .assert(|view| {
            assert_eq!(
                view.messages("alice"),
                // One step's messages are observed in the order of their text.
                [
                    "chunk-generated orewyn:world 62 62",
                    "chunk-loaded orewyn:world 62 62",
                    "loaded orewyn:world"
                ]
            );
        });
}
