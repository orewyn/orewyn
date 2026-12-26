//! World selection: the `worlds` lists and their defaults.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::collections::BTreeMap;

use orewyn::plugin::{Manifest, WorldLists, WorldSelect, valid_pattern, world_matches};
use proptest::prelude::*;

const ENGINE: &str = "[provides]\n\"test:engine-motion/api\" = \"1.0\"\n";

fn manifest(kind: &str, extra: &str) -> Manifest {
    Manifest::parse(&format!(
        "id = \"acme:bedwars\"\nversion = \"1\"\nkind = \"{kind}\"\n{extra}"
    ))
    .unwrap()
}

fn lists(worlds: &[(&str, &[&str])]) -> WorldLists {
    let worlds: BTreeMap<String, Vec<String>> = worlds
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
        .collect();
    WorldLists::new(&worlds).unwrap()
}

#[test]
fn defaults_follow_the_kind_and_children_override_parents() {
    let s = WorldLists::default();
    let ext = manifest("extension", "");
    let found = manifest("foundation", ENGINE);
    assert_eq!(
        s.selection(&ext, "orewyn:lobby"),
        WorldSelect::Patterns(vec!["orewyn:lobby".into()])
    );
    assert_eq!(s.selection(&found, "orewyn:lobby"), WorldSelect::All);
    let s = lists(&[
        ("acme:bedwars", &["a:one"]),
        ("acme:bedwars/kit", &["a:two"]),
    ]);
    let of = |id: &str| s.worlds_of(&id.parse().unwrap()).map(<[String]>::to_vec);
    assert_eq!(of("acme:bedwars/kit"), Some(vec!["a:two".into()]));
    assert_eq!(of("acme:bedwars/shop"), Some(vec!["a:one".into()]));
}

#[test]
fn only_a_trailing_star_is_a_pattern() {
    assert!(valid_pattern("acme:match-*") && valid_pattern("orewyn:arena"));
    assert!(!valid_pattern("acme:*-match") && !valid_pattern("*") && !valid_pattern("a**"));
    let bad: BTreeMap<String, Vec<String>> =
        [("acme:x".to_owned(), vec!["a:*b".to_owned()])].into();
    assert!(WorldLists::new(&bad).is_err());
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
