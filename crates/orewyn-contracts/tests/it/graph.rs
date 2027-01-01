//! The dependency graph: errors that name the plugins and the contract.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::{Catalog, id, manifest, no_off};
use std::collections::BTreeMap;

use orewyn_contracts::{GraphError, conflict_report, event_conflicts, field_conflicts, resolve};

#[test]
fn a_missing_contract_names_plugin_and_contract() {
    let b = manifest("x:b", "[requires]\n\"t:b/api\" = \"^1\"");
    let err = resolve(&[b], &no_off(), &Catalog).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("x:b") && text.contains("t:b/api"), "{text}");
    assert!(matches!(err, GraphError::Missing { .. }));
}

#[test]
fn a_version_conflict_names_both_sides() {
    let p = manifest("x:p", "[provides]\n\"t:b/api\" = \"1.2\"");
    let c = manifest("x:c", "[requires]\n\"t:b/api\" = \"^2\"");
    let text = resolve(&[p, c], &no_off(), &Catalog)
        .unwrap_err()
        .to_string();
    assert!(
        text.contains("x:c") && text.contains("x:p") && text.contains("^2"),
        "{text}"
    );
}

#[test]
fn a_cycle_is_an_error_that_lists_it() {
    let a = manifest(
        "x:a",
        "[provides]\n\"t:a/api\" = \"1\"\n[requires]\n\"t:b/api\" = \"1\"",
    );
    let b = manifest(
        "x:b",
        "[provides]\n\"t:b/api\" = \"1\"\n[requires]\n\"t:a/api\" = \"1\"",
    );
    let err = resolve(&[a, b], &no_off(), &Catalog).unwrap_err();
    let GraphError::Cycle(path) = &err else {
        panic!("{err}");
    };
    assert_eq!(path.first(), path.last());
    assert!(err.to_string().contains("x:a") && err.to_string().contains("x:b"));
}

#[test]
fn an_optional_cycle_counts_too() {
    let a = manifest(
        "x:a",
        "[provides]\n\"t:a/api\" = \"1\"\n[optional]\n\"t:a/api\" = \"1\"",
    );
    assert!(matches!(
        resolve(&[a], &no_off(), &Catalog),
        Err(GraphError::Cycle(_))
    ));
}

#[test]
fn two_providers_of_an_exclusive_contract_are_an_error() {
    let p1 = manifest("x:p1", "[provides]\n\"t:b/api\" = \"1\"");
    let p2 = manifest("x:p2", "[provides]\n\"t:b/api\" = \"1\"");
    let err = resolve(&[p2, p1], &no_off(), &Catalog).unwrap_err();
    assert!(err.to_string().contains("x:p1") && err.to_string().contains("x:p2"));
    // A shared contract takes both.
    let s1 = manifest("x:s1", "[provides]\n\"t:a/api\" = \"1\"");
    let s2 = manifest("x:s2", "[provides]\n\"t:a/api\" = \"1\"");
    let ok = resolve(&[s1, s2], &no_off(), &Catalog).unwrap();
    assert_eq!(ok.providers["t:a/api"].len(), 2);
}

#[test]
fn an_unknown_contract_is_refused() {
    let a = manifest("x:a", "[provides]\n\"t:zzz/api\" = \"1\"");
    assert!(matches!(
        resolve(&[a], &no_off(), &Catalog),
        Err(GraphError::UnknownContract { .. })
    ));
}

#[test]
fn turning_a_provider_off_turns_its_hard_dependents_off_but_not_optional_ones() {
    let p = manifest("x:p", "[provides]\n\"t:b/api\" = \"1\"");
    let hard = manifest("x:hard", "[requires]\n\"t:b/api\" = \"1\"");
    let soft = manifest("x:soft", "[optional]\n\"t:b/api\" = \"1\"");
    let deep = manifest(
        "x:deep",
        "[provides]\n\"t:c/api\" = \"1\"\n[requires]\n\"t:b/api\" = \"1\"",
    );
    let after = manifest("x:after", "[requires]\n\"t:c/api\" = \"1\"");
    let mut off = no_off();
    off.insert(id("x:p"), "toggled off".to_owned());
    let r = resolve(&[p, hard, soft, deep, after], &off, &Catalog).unwrap();
    assert_eq!(r.enabled, [id("x:soft")]);
    let reasons: Vec<_> = r.disabled.iter().map(|d| d.plugin.as_str()).collect();
    assert_eq!(reasons, ["x:after", "x:deep", "x:hard", "x:p"]);
}

#[test]
fn disabling_follows_hard_dependents_at_run_time() {
    let p = manifest("x:p", "[provides]\n\"t:b/api\" = \"1\"");
    let hard = manifest("x:hard", "[requires]\n\"t:b/api\" = \"1\"");
    let soft = manifest("x:soft", "[optional]\n\"t:b/api\" = \"1\"");
    let r = resolve(&[p, hard, soft], &no_off(), &Catalog).unwrap();
    assert_eq!(r.disabling(&id("x:p")), [id("x:hard"), id("x:p")]);
}

#[test]
fn two_plugins_that_set_one_field_in_one_band_are_a_conflict_without_rank() {
    let a = manifest("x:a", "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]");
    let b = manifest(
        "x:b",
        "[events.\"orewyn:status/ping\"]\nsets = [\"motd\", \"max\"]",
    );
    let report = conflict_report(&[&b, &a], &BTreeMap::new(), &[]);
    let text = report.to_string();
    assert!(!report.errors.is_empty(), "{text}");
    assert!(
        text.contains("x:a") && text.contains("x:b") && text.contains("motd"),
        "{text}"
    );
    let c = manifest("x:c", "[events.\"orewyn:status/ping\"]\nsets = [\"max\"]");
    assert!(
        conflict_report(&[&a, &c], &BTreeMap::new(), &[])
            .errors
            .is_empty()
    );
    let rank = [id("x:a"), id("x:b")];
    assert!(
        conflict_report(&[&a, &b], &BTreeMap::new(), &rank)
            .errors
            .is_empty()
    );
}

#[test]
fn plugins_that_take_different_items_are_no_conflict() {
    let takes = |plugin: &str, items: &str| {
        let sub = "[events.\"orewyn:player/use-item-on-block\"]\nsets = [\"cost\"]";
        manifest(plugin, &format!("{sub}\n{items}"))
    };
    let comb = takes("x:comb", "items = [\"minecraft:honeycomb\"]");
    let axe = takes("x:axe", "items = [\"minecraft:iron_axe\"]");
    let both = takes(
        "x:both",
        "items = [\"minecraft:honeycomb\", \"minecraft:stick\"]",
    );
    let every = takes("x:every", "");
    let errors = |plugins: &[&_], rank: &[_]| {
        let report = conflict_report(plugins, &BTreeMap::new(), rank);
        report
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<String>()
    };
    assert_eq!(errors(&[&comb, &axe], &[]), "");
    let text = errors(&[&comb, &axe, &both], &[]);
    assert!(text.contains("x:both, x:comb all"), "{text}");
    let text = errors(&[&axe, &every], &[]);
    assert!(text.contains("x:axe, x:every all"), "{text}");
    // A rank orders the two that meet; the third needs none.
    let rank = [id("x:comb"), id("x:both")];
    assert_eq!(errors(&[&comb, &axe, &both], &rank), "");
}

#[test]
fn plugins_that_take_one_item_on_different_blocks_are_no_conflict() {
    let takes = |plugin: &str, blocks: &str| {
        let sub = "[events.\"orewyn:player/use-item-on-block\"]\nsets = [\"cost\"]";
        let axe = "items = [\"minecraft:iron_axe\"]";
        manifest(plugin, &format!("{sub}\n{axe}\n{blocks}"))
    };
    let logs = takes("x:logs", "blocks = [\"minecraft:oak_log\"]");
    let copper = takes("x:copper", "blocks = [\"minecraft:copper_block\"]");
    let every = takes("x:every", "");
    let errors = |plugins: &[&_]| {
        let report = conflict_report(plugins, &BTreeMap::new(), &[]);
        report
            .errors
            .iter()
            .map(ToString::to_string)
            .collect::<String>()
    };
    assert_eq!(errors(&[&logs, &copper]), "");
    let text = errors(&[&copper, &every]);
    assert!(text.contains("x:copper, x:every all"), "{text}");
}

#[test]
fn a_query_of_a_component_nobody_defines_is_refused() {
    let a = manifest("x:a", "[queries.q]\nread = [\"x:ghost\"]");
    assert!(matches!(
        field_conflicts(&[&a]),
        Err(GraphError::UnknownComponent { .. })
    ));
}

#[test]
fn a_plugin_cannot_define_the_event_of_another() {
    let define = "[events.defines.\"acme:shop/sale\"]\n";
    let shop = manifest("acme:shop", define);
    let other = manifest("acme:zzz", define);
    for set in [[shop.clone(), other.clone()], [other, shop]] {
        let err = event_conflicts(&set).unwrap_err().to_string();
        assert_eq!(
            err,
            "acme:shop and acme:zzz both define the event acme:shop/sale; remove one of them"
        );
    }
}
