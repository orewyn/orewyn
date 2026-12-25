//! The kind of a plugin: a string or a list, and the engine contract rules.
#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::plugin::{ENGINE_CONTRACTS, Kind, Manifest, ManifestError};
use proptest::prelude::*;

const MOTION: &str = "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n";

fn parse(kind: &str, extra: &str) -> Result<Manifest, ManifestError> {
    Manifest::parse(&format!(
        "id = \"acme:physics\"\nversion = \"0.1.0\"\nkind = {kind}\n{extra}"
    ))
}

fn reason(r: Result<Manifest, ManifestError>) -> String {
    r.unwrap_err().to_string()
}

#[test]
fn a_string_is_a_list_of_one() {
    let m = parse("\"extension\"", "").unwrap();
    assert!(m.kind.is_extension() && !m.kind.is_foundation());
    assert_eq!(m.kind, Kind::Extension);
    let both = parse("[\"foundation\", \"extension\"]", MOTION).unwrap();
    assert!(both.kind.is_extension() && both.kind.is_foundation());
}

#[test]
fn a_plugin_can_provide_several_engine_contracts() {
    let both = "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n\"test:engine-collision/api\" = \"1.0\"\n\"acme:physics/api\" = \"0.1\"\n";
    assert!(parse("[\"foundation\", \"extension\"]", both).is_ok());
    assert!(parse("\"foundation\"", both).is_ok());
}

#[test]
fn an_empty_or_repeated_kind_is_refused_with_the_plugin_id() {
    let why = reason(parse("[]", ""));
    assert!(
        why.contains("acme:physics") && why.contains("empty list"),
        "{why}"
    );
    let why = reason(parse("[\"extension\", \"extension\"]", ""));
    assert!(
        why.contains("acme:physics") && why.contains("`extension` twice"),
        "{why}"
    );
}

#[test]
fn a_foundation_needs_an_engine_contract_and_an_engine_contract_needs_a_foundation() {
    let why = reason(parse("\"foundation\"", ""));
    assert!(
        why.contains("acme:physics") && why.contains("needs an engine contract"),
        "{why}"
    );
    let why = reason(parse(
        "[\"foundation\", \"extension\"]",
        "[provides]\n\"acme:physics/api\" = \"1\"\n",
    ));
    assert!(why.contains("needs an engine contract"), "{why}");
    let why = reason(parse("\"extension\"", MOTION));
    assert!(
        why.contains("test:engine-motion/api") && why.contains("needs the kind `foundation`"),
        "{why}"
    );
}

#[test]
fn a_foundation_of_a_removed_contract_is_refused_and_named() {
    for removed in [
        "orewyn:world-storage/api",
        "orewyn:lighting/api",
        "orewyn:world-upgrade/api",
        "orewyn:service-storage/api",
    ] {
        let provides = format!("[provides]\n\"{removed}\" = \"0.1\"\n");
        let why = reason(parse("\"foundation\"", &provides));
        assert!(
            why.contains("acme:physics") && why.contains(&format!("not among them: {removed}")),
            "{why}"
        );
    }
}

#[test]
fn the_engine_list_is_not_empty() {
    assert!(!ENGINE_CONTRACTS.is_empty());
}

proptest! {
    /// The parser accepts exactly the non-empty lists without repeats.
    #[test]
    fn kind_lists_are_accepted_when_not_empty_and_without_repeats(
        picks in prop::collection::vec(prop::bool::ANY, 0..4)
    ) {
        let names: Vec<&str> = picks
            .iter()
            .map(|f| if *f { "foundation" } else { "extension" })
            .collect();
        let list = format!("[{}]", names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "));
        // Give a foundation its engine contract so only the list rule is under test.
        let extra = if names.contains(&"foundation") { MOTION } else { "" };
        let unique = names.iter().enumerate().all(|(i, n)| !names[..i].contains(n));
        let parsed = parse(&list, extra);
        prop_assert_eq!(parsed.is_ok(), !names.is_empty() && unique);
        if names.len() == 1 {
            let single = parse(&format!("\"{}\"", names[0]), extra).unwrap();
            prop_assert_eq!(single.kind, parsed.unwrap().kind);
        }
    }
}
