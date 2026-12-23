//! The block arguments of `setblock` and `fill`: `name[property=value,...]`, and in a filter
//! also a tag written with `#`.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_world::BlockRegistry;

/// What a state of the world has to be.
pub(super) struct Predicate {
    blocks: BTreeSet<String>,
    properties: Vec<(String, String)>,
}

impl Predicate {
    pub(super) fn holds(&self, registry: &BlockRegistry, state: u32) -> bool {
        let named = registry
            .block_name(state)
            .is_some_and(|n| self.blocks.contains(n));
        named
            && registry.state(state).is_some_and(|info| {
                self.properties.iter().all(|(name, value)| {
                    info.properties
                        .iter()
                        .any(|(k, v)| **k == **name && **v == **value)
                })
            })
    }
}

/// An ID with vanilla's default namespace.
pub(super) fn full_id(name: &str) -> String {
    match name.strip_prefix('#') {
        Some(tag) => format!("#{}", full_id(tag)),
        None if name.contains(':') => name.to_owned(),
        None => format!("minecraft:{name}"),
    }
}

/// The name and the properties that a word writes.
fn split(text: &str) -> Result<(String, Vec<(String, String)>), String> {
    if text.contains('{') {
        return Err("Block data is not supported yet".to_owned());
    }
    let Some((name, rest)) = text.split_once('[') else {
        return Ok((full_id(text), Vec::new()));
    };
    let name = full_id(name);
    let inside = rest
        .strip_suffix(']')
        .ok_or("Expected closing ] for block state properties")?;
    let mut properties: Vec<(String, String)> = Vec::new();
    for pair in inside.split(',').filter(|p| !p.is_empty()) {
        let Some((key, value)) = pair.split_once('=') else {
            return Err(format!(
                "Expected value for property '{pair}' on block {name}"
            ));
        };
        if properties.iter().any(|(k, _)| k == key) {
            return Err(format!(
                "Property '{key}' can only be set once for block {name}"
            ));
        }
        properties.push((key.to_owned(), value.to_owned()));
    }
    Ok((name, properties))
}

/// Checks that each property is one of the block and takes its value.
fn check(
    registry: &BlockRegistry,
    name: &str,
    properties: &[(String, String)],
) -> Result<(), String> {
    let default = registry
        .state_id_or_default(name, &[])
        .ok_or_else(|| format!("Unknown block type '{name}'"))?;
    for (key, value) in properties {
        let known = registry
            .state(default)
            .is_some_and(|s| s.properties.iter().any(|(k, _)| **k == **key));
        if !known {
            return Err(format!("Block {name} does not have property '{key}'"));
        }
        if registry
            .state_id_or_default(name, &[(key, value)])
            .is_none()
        {
            return Err(format!(
                "Block {name} does not accept '{value}' for {key} property"
            ));
        }
    }
    Ok(())
}

/// The state that a block argument names; what it does not say is the block's default.
pub(super) fn state(registry: &BlockRegistry, text: &str) -> Result<u32, String> {
    if text.starts_with('#') {
        return Err("Tags aren't allowed here; only actual blocks are".to_owned());
    }
    let (name, properties) = split(text)?;
    check(registry, &name, &properties)?;
    let pairs: Vec<(&str, &str)> = properties
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    registry
        .state_id_or_default(&name, &pairs)
        .ok_or_else(|| format!("Unknown block type '{name}'"))
}

/// What a filter argument means.
pub(super) fn predicate(
    registry: &BlockRegistry,
    tags: &BTreeMap<String, BTreeSet<String>>,
    text: &str,
) -> Result<Predicate, String> {
    let (name, properties) = split(text)?;
    let blocks = if let Some(tag) = name.strip_prefix('#') {
        tags.get(tag)
            .cloned()
            .ok_or_else(|| format!("Unknown block tag '{tag}'"))?
    } else {
        check(registry, &name, &properties)?;
        BTreeSet::from([name])
    };
    Ok(Predicate { blocks, properties })
}
