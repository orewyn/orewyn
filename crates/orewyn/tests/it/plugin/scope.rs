//! Scope settings, world selection and the refusals.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::collections::BTreeMap;

use orewyn::plugin::{
    Manifest, Scope, ScopeSettings, WorldSelect, check_scope, valid_pattern, world_matches,
};
use proptest::prelude::*;

const ENGINE: &str = "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n";

fn manifest(kind: &str, extra: &str) -> Manifest {
    Manifest::parse(&format!(
        "id = \"acme:bedwars\"\nversion = \"1\"\nkind = \"{kind}\"\n{extra}"
    ))
    .unwrap()
}

fn settings(scope: &[(&str, &str)], worlds: &[(&str, &[&str])]) -> ScopeSettings {
    let scopes: BTreeMap<String, String> = scope
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let worlds: BTreeMap<String, Vec<String>> = worlds
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
        .collect();
    ScopeSettings::new(&scopes, &worlds).unwrap()
}

#[test]
fn a_scope_the_manifest_does_not_declare_is_refused_with_the_declared_scopes() {
    let m = manifest("extension", "[scaling]\nsafe = [\"instance\"]");
    let why = check_scope(&m, Scope::World).unwrap_err();
    assert!(
        why.contains("acme:bedwars") && why.contains("declares only: instance"),
        "{why}"
    );
    let none = manifest("extension", "");
    assert!(
        check_scope(&none, Scope::World)
            .unwrap_err()
            .contains("none")
    );
}

#[test]
fn region_safe_includes_world_safe_and_allows_region_scope() {
    let m = manifest("extension", "[scaling]\nsafe = [\"region\"]");
    assert!(check_scope(&m, Scope::World).is_ok());
    assert!(check_scope(&m, Scope::Region).is_ok());
}

#[test]
fn a_plugin_that_is_only_world_safe_is_refused_at_region_scope_with_a_reason() {
    let m = manifest("extension", "[scaling]\nsafe = [\"world\"]");
    let why = check_scope(&m, Scope::Region).unwrap_err();
    assert!(
        why.contains("scope = \"region\"") && why.contains("declares only: world"),
        "{why}"
    );
    let none = manifest("extension", "");
    assert!(
        check_scope(&none, Scope::Region)
            .unwrap_err()
            .contains("none")
    );
}

#[test]
fn region_scope_refuses_the_status_ping() {
    let m = manifest(
        "extension",
        "[scaling]\nsafe = [\"region\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]",
    );
    let why = check_scope(&m, Scope::Region).unwrap_err();
    assert!(
        why.contains("orewyn:status/ping") && why.contains("region"),
        "{why}"
    );
}

#[test]
fn world_scope_refuses_the_status_ping() {
    let m = manifest(
        "extension",
        "[scaling]\nsafe = [\"world\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]",
    );
    let why = check_scope(&m, Scope::World).unwrap_err();
    assert!(why.contains("orewyn:status/ping"), "{why}");
    assert!(check_scope(&m, Scope::Instance).is_ok());
}

#[test]
fn defaults_follow_the_kind_and_children_override_parents() {
    let s = ScopeSettings::default();
    let ext = manifest("extension", "");
    let found = manifest("foundation", ENGINE);
    assert_eq!(
        s.selection(&ext, "orewyn:lobby"),
        WorldSelect::Patterns(vec!["orewyn:lobby".into()])
    );
    assert_eq!(s.selection(&found, "orewyn:lobby"), WorldSelect::All);
    let s = settings(
        &[("acme:bedwars", "world")],
        &[("acme:bedwars", &["a:one"])],
    );
    assert_eq!(
        s.scope_of(&"acme:bedwars/kit".parse().unwrap()),
        Ok(Scope::World)
    );
    let s = settings(
        &[("acme:bedwars", "world"), ("acme:bedwars/kit", "instance")],
        &[],
    );
    assert_eq!(
        s.scope_of(&"acme:bedwars/kit".parse().unwrap()),
        Ok(Scope::Instance)
    );
    assert!(
        settings(&[("acme:x", "galaxy")], &[])
            .scope_of(&"acme:x".parse().unwrap())
            .is_err()
    );
}

#[test]
fn only_a_trailing_star_is_a_pattern() {
    assert!(valid_pattern("acme:match-*") && valid_pattern("orewyn:arena"));
    assert!(!valid_pattern("acme:*-match") && !valid_pattern("*") && !valid_pattern("a**"));
    let bad: BTreeMap<String, Vec<String>> =
        [("acme:x".to_owned(), vec!["a:*b".to_owned()])].into();
    assert!(ScopeSettings::new(&BTreeMap::new(), &bad).is_err());
}

proptest! {
    #[test]
    fn a_star_entry_matches_exactly_the_ids_with_that_prefix(
        prefix in "[a-z]{1,4}:[a-z-]{0,4}",
        id in "[a-z]{1,4}:[a-z-]{0,6}",
    ) {
        let pattern = format!("{prefix}*");
        prop_assert_eq!(world_matches(&pattern, &id), id.starts_with(&prefix));
        prop_assert_eq!(world_matches(&prefix, &id), id == prefix);
    }
}
