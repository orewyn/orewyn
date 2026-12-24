//! The whole vanilla advancement set.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test"
)]

use crate::vanilla::progress::common;

use orewyn::vanilla::progress::{Catalogue, Trigger};

#[test]
fn every_vanilla_advancement_loads() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let dir = common::data().join("data/minecraft/advancement");
    assert_eq!(catalogue.len(), common::count_json(&dir));
    assert!(catalogue.len() > 1900, "{}", catalogue.len());
    for i in catalogue.indices() {
        let a = catalogue.advancement(i).unwrap();
        assert!(!a.requirements.is_empty(), "{}", a.id);
    }
}

#[test]
fn the_unsupported_parts_are_the_committed_list() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let found: Vec<&str> = catalogue.unsupported().iter().map(String::as_str).collect();
    let committed: Vec<&str> = include_str!("../../../vanilla/progress/unsupported.txt")
        .lines()
        .collect();
    assert_eq!(found, committed);
}

#[test]
fn every_trigger_of_the_vanilla_registry_is_in_the_table() {
    let Some(registries) = common::registries() else {
        return;
    };
    let mut want: Vec<String> = registries["minecraft:trigger_type"]["entries"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let mut have: Vec<String> = Trigger::ALL
        .iter()
        .map(|t| format!("minecraft:{}", t.name()))
        .collect();
    want.sort();
    have.sort();
    assert_eq!(have, want);
}

/// Every trigger type the vanilla data uses finds criteria in its index.
#[test]
fn every_used_trigger_is_reachable() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let mut used = std::collections::BTreeSet::new();
    for i in catalogue.indices() {
        for c in catalogue.advancement(i).unwrap().criteria() {
            used.insert(catalogue.criterion(c).unwrap().trigger);
        }
    }
    assert!(used.len() >= 50, "{used:?}");
    let progress = orewyn::vanilla::progress::Progress::new(&catalogue);
    for t in used.iter().filter(|&&t| t != Trigger::Impossible) {
        assert!(progress.listening(*t) > 0, "{}", t.name());
    }
}

#[test]
fn shown_advancements_have_positions() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    for i in catalogue.indices() {
        let a = catalogue.advancement(i).unwrap();
        if a.display.is_some() {
            let key = (a.root, a.position.0.to_bits(), a.position.1.to_bits());
            assert!(seen.insert(key), "{} overlaps", a.id);
            assert!(a.position.1 >= 0.0, "{}", a.id);
        }
    }
    let _: &Catalogue = &catalogue;
}

/// Recipe unlocking is nearly all of vanilla's criteria, so these must be filed
/// by the item, not checked on every inventory change.
#[test]
fn inventory_criteria_are_indexed_by_item() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let mut unfiled = 0;
    for i in catalogue.indices() {
        for c in catalogue.advancement(i).unwrap().criteria() {
            let c = catalogue.criterion(c).unwrap();
            if c.trigger == Trigger::InventoryChanged {
                let ids = c.conditions.required_ids(&["changed", "id"]);
                unfiled += usize::from(ids.is_none());
            }
        }
    }
    assert!(unfiled <= 1, "{unfiled}");
}
