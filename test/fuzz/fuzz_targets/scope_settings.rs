//! The scope and world settings of plugins, and the world patterns: no panic.
#![no_main]

use std::collections::BTreeMap;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (String, String, String, String)| {
    let (id, scope, pattern, world) = input;
    let scopes = BTreeMap::from([(id.clone(), scope)]);
    let worlds = BTreeMap::from([(id.clone(), vec![pattern.clone()])]);
    let _ = orewyn::plugin::ScopeSettings::new(&scopes, &worlds);
    let _ = orewyn::plugin::valid_pattern(&pattern);
    let _ = orewyn::plugin::world_matches(&pattern, &world);
    let _ = orewyn::plugin::Scope::parse(&id);
});
