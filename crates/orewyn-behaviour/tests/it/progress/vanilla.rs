//! The trigger types against vanilla's registry.

use crate::progress::common;

use orewyn_behaviour::progress::Trigger;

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
