//! Checks across plugins: fields and components.

use std::collections::BTreeMap;

use crate::error::GraphError;
use crate::events::HOST_COMPONENTS;
use crate::id::PluginId;
use crate::manifest::Manifest;

/// Fails if two plugins set the same field of an event, or two define the
/// same component, or a query names a component that nobody defines. The
/// result does not depend on the order of `plugins`.
///
/// # Errors
///
/// The first conflict in plugin-ID order.
pub fn field_conflicts(plugins: &[&Manifest]) -> Result<(), GraphError> {
    let mut sorted: Vec<&Manifest> = plugins.to_vec();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    let mut fields: BTreeMap<(&str, &str), &PluginId> = BTreeMap::new();
    let mut components: BTreeMap<&str, &PluginId> = BTreeMap::new();
    for m in &sorted {
        for (event, sub) in &m.events {
            for field in &sub.sets {
                if let Some(first) = fields.insert((event, field), &m.id) {
                    return Err(GraphError::FieldConflict {
                        event: event.clone(),
                        field: field.clone(),
                        first: first.clone(),
                        second: m.id.clone(),
                    });
                }
            }
        }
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
