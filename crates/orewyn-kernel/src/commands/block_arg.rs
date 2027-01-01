//! The block arguments of `setblock` and `fill`: `name[property=value,...]`, and in a filter
//! also a tag written with `#`. Both may end in the data of a block entity, `{...}`.

use orewyn_datapack::RegistryTags;
use std::collections::{BTreeSet};

use orewyn_shared::world::BlockRegistry;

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
        None => crate::model::full_id(name),
    }
}

/// The name, the properties and the data that an argument writes.
type Parts<'a> = (String, Vec<(String, String)>, Option<&'a str>);

fn split(text: &str) -> Result<Parts<'_>, String> {
    let (text, data) = match text.find('{') {
        Some(at) => {
            let (text, data) = text.split_at_checked(at).unwrap_or((text, ""));
            (text, Some(data))
        }
        None => (text, None),
    };
    let Some((name, rest)) = text.split_once('[') else {
        return Ok((full_id(text), Vec::new(), data));
    };
    let name = full_id(name);
    let inside = rest
        .strip_suffix(']')
        .ok_or("Expected closing ] for block state properties")?;
    let mut properties: Vec<(String, String)> = Vec::new();
    for pair in inside.split(',').filter(|p| !p.is_empty()) {
        let Some((key, value)) = pair.trim().split_once('=') else {
            return Err(format!(
                "Expected value for property '{pair}' on block {name}"
            ));
        };
        let (key, value) = (key.trim(), value.trim());
        if properties.iter().any(|(k, _)| k == key) {
            return Err(format!(
                "Property '{key}' can only be set once for block {name}"
            ));
        }
        properties.push((key.to_owned(), value.to_owned()));
    }
    Ok((name, properties, data))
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

/// The state that a block argument names, and the data that it writes; what it does not say
/// about the state is the block's default.
pub(super) fn state<'a>(
    registry: &BlockRegistry,
    text: &'a str,
) -> Result<(u32, Option<&'a str>), String> {
    if text.starts_with('#') {
        return Err("Tags aren't allowed here; only actual blocks are".to_owned());
    }
    let (name, properties, data) = split(text)?;
    check(registry, &name, &properties)?;
    let pairs: Vec<(&str, &str)> = properties
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    registry
        .state_id_or_default(&name, &pairs)
        .map(|state| (state, data))
        .ok_or_else(|| format!("Unknown block type '{name}'"))
}

/// What a filter argument means, and the data that it asks of the block entity.
pub(super) fn predicate<'a>(
    registry: &BlockRegistry,
    tags: &RegistryTags,
    text: &'a str,
) -> Result<(Predicate, Option<&'a str>), String> {
    let (name, properties, data) = split(text)?;
    let blocks = if let Some(tag) = name.strip_prefix('#') {
        tags.get(tag)
            .map(|t| t.members().iter().map(ToString::to_string).collect())
            .ok_or_else(|| format!("Unknown block tag '{tag}'"))?
    } else {
        check(registry, &name, &properties)?;
        BTreeSet::from([name])
    };
    Ok((Predicate { blocks, properties }, data))
}
