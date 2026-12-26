//! A plugin of any shape may provide engine contracts, and the removed key `kind`.
#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::plugin::{ENGINE_CONTRACTS, Manifest};

fn parse(extra: &str) -> Manifest {
    Manifest::parse(&format!(
        "id = \"acme:physics\"\nversion = \"0.1.0\"\n{extra}"
    ))
    .unwrap()
}

#[test]
fn a_manifest_with_the_removed_key_kind_loads_and_is_marked() {
    for kind in [
        "\"extension\"",
        "\"foundation\"",
        "[\"foundation\", \"extension\"]",
        "[]",
    ] {
        assert!(
            parse(&format!("kind = {kind}\n")).has_removed_kind,
            "{kind}"
        );
    }
    assert!(!parse("").has_removed_kind);
}

#[test]
fn a_plugin_provides_engine_contracts_beside_events_and_its_own_contracts() {
    let m = parse(
        "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n\"test:engine-collision/api\" = \"1.0\"\n\
         \"acme:physics/api\" = \"0.1\"\n[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n",
    );
    assert_eq!(m.provides.len(), 3);
    assert_eq!(m.events.len(), 1);
}

#[test]
fn the_engine_list_is_not_empty() {
    assert!(!ENGINE_CONTRACTS.is_empty());
}
