//! Checks across plugins: components, commands and claimed blocks.

use std::collections::BTreeMap;

use crate::plugin::error::GraphError;
use crate::plugin::events::HOST_COMPONENTS;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::{BlockHook, Manifest};

/// Fails if two plugins add the same command or define the same component, or a query names a component that nobody defines. The
/// result does not depend on the order of `plugins`.
///
/// # Errors
///
/// The first conflict in plugin-ID order.
// complexity: 23, from before the limit (#1446)
pub fn field_conflicts(plugins: &[&Manifest]) -> Result<(), GraphError> {
    let mut sorted: Vec<&Manifest> = plugins.to_vec();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut components: BTreeMap<&str, &PluginId> = BTreeMap::new();
    for m in &sorted {
        for c in m.components.keys() {
            if let Some(first) = components.insert(c, &m.id) {
                return Err(GraphError::ComponentConflict {
                    component: c.clone(),
                    first: first.clone(),
                    second: m.id.clone(),
                });
            }
        }
    }
    let mut commands: BTreeMap<&str, &PluginId> = BTreeMap::new();
    for m in &sorted {
        for name in m.commands.keys() {
            if let Some(first) = commands.insert(name, &m.id) {
                return Err(GraphError::CommandConflict {
                    command: name.clone(),
                    first: first.clone(),
                    second: m.id.clone(),
                });
            }
        }
    }
    for m in &sorted {
        for q in m.queries.values() {
            let names = q
                .read
                .iter()
                .chain(&q.write)
                .chain(&q.with)
                .chain(&q.without);
            for c in names {
                let known = HOST_COMPONENTS.iter().any(|(h, _)| h == c)
                    || components.contains_key(c.as_str());
                if !known {
                    return Err(GraphError::UnknownComponent {
                        plugin: m.id.clone(),
                        component: c.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Fails if two plugins claim the same pair of a block and a hook. The result does not
/// depend on the order of `plugins`.
///
/// # Errors
///
/// The first pair in plugin-ID order that two plugins claim.
pub fn block_conflicts(plugins: &[&Manifest]) -> Result<(), GraphError> {
    let mut sorted: Vec<&Manifest> = plugins.to_vec();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut claims: BTreeMap<(&str, BlockHook), &PluginId> = BTreeMap::new();
    let pairs = sorted.iter().flat_map(|m| {
        let hooks = m.blocks.iter();
        hooks.flat_map(move |(b, hooks)| hooks.iter().map(move |h| (b.as_str(), *h, &m.id)))
    });
    for (block, hook, second) in pairs {
        if let Some(first) = claims.insert((block, hook), second) {
            return Err(GraphError::BlockConflict {
                block: block.to_owned(),
                hook,
                first: first.clone(),
                second: second.clone(),
            });
        }
    }
    Ok(())
}
