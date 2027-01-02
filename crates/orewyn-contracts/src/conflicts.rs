//! Checks across plugins: components, registry entries, commands, named permissions, events and claimed blocks.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::error::GraphError;
use crate::plugin::events::HOST_COMPONENTS;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::{BlockHook, Manifest, PermissionPattern};

/// The first name, in plugin-ID order, that two of the `sorted` plugins hold, with both.
fn duplicate<'a, I: Iterator<Item = &'a String>>(
    sorted: &[&'a Manifest],
    names: impl Fn(&'a Manifest) -> I,
) -> Option<(String, PluginId, PluginId)> {
    let mut owners: BTreeMap<&str, &PluginId> = BTreeMap::new();
    sorted.iter().find_map(|&m| {
        names(m).find_map(|name| {
            let first = owners.insert(name, &m.id)?;
            Some((name.clone(), first.clone(), m.id.clone()))
        })
    })
}

/// Fails if two plugins define the same event. `installed` is every plugin, also one that is
/// off: its event stays its own.
///
/// # Errors
///
/// The first conflict in plugin-ID order.
pub fn event_conflicts<M: Borrow<Manifest>>(installed: &[M]) -> Result<(), GraphError> {
    let mut sorted: Vec<&Manifest> = installed.iter().map(Borrow::borrow).collect();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    // Subscribers trust an event by its one definer, which also runs its apply hook.
    match duplicate(&sorted, |m| m.defines.keys()) {
        Some((event, first, second)) => Err(GraphError::EventConflict {
            event,
            first,
            second,
        }),
        None => Ok(()),
    }
}

/// Fails if two plugins add the same registry entry or command, declare the same named permission or define the
/// same component, or a query names a component that nobody defines. The result does
/// not depend on the order of `plugins`.
///
/// # Errors
///
/// The first conflict in plugin-ID order.
pub fn field_conflicts<'a>(plugins: &[&'a Manifest]) -> Result<(), GraphError> {
    let mut sorted: Vec<&'a Manifest> = plugins.to_vec();
    sorted.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some((component, first, second)) = duplicate(&sorted, |m| m.components.keys()) {
        return Err(GraphError::ComponentConflict {
            component,
            first,
            second,
        });
    }
    // Tags add to each other; an entry has one owner.
    let entries = |m: &'a Manifest| {
        m.data
            .keys()
            .filter(|p| p.split('/').nth(2) != Some("tags"))
    };
    if let Some((file, first, second)) = duplicate(&sorted, entries) {
        return Err(GraphError::EntryConflict {
            file,
            first,
            second,
        });
    }
    if let Some((command, first, second)) = duplicate(&sorted, |m| m.commands.keys()) {
        return Err(GraphError::CommandConflict {
            command,
            first,
            second,
        });
    }
    // The names that commands generate are in this table too, so no plugin sets their level.
    if let Some((permission, first, second)) = duplicate(&sorted, |m| m.named_permissions.keys()) {
        return Err(GraphError::PermissionConflict {
            permission,
            first,
            second,
        });
    }
    family_conflicts(&sorted)?;
    let components: BTreeSet<&str> = sorted
        .iter()
        .flat_map(|m| m.components.keys().map(String::as_str))
        .collect();
    for m in &sorted {
        for q in m.queries.values() {
            let names = q
                .read
                .iter()
                .chain(&q.write)
                .chain(&q.with)
                .chain(&q.without);
            for c in names {
                let known =
                    HOST_COMPONENTS.iter().any(|(h, _)| h == c) || components.contains(c.as_str());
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

/// Fails if the regular expression of one plugin takes a name of another, or if the fixed
/// texts of two overlap, so that a name has one owner.
fn family_conflicts(sorted: &[&Manifest]) -> Result<(), GraphError> {
    let families: Vec<(&PluginId, &PermissionPattern)> = sorted
        .iter()
        .flat_map(|m| m.permission_patterns.values().map(move |p| (&m.id, p)))
        .collect();
    for (at, (first, one)) in families.iter().enumerate() {
        let overlapping = families.iter().skip(at + 1).find(|(id, other)| {
            id != first
                && (one.prefix.starts_with(&other.prefix) || other.prefix.starts_with(&one.prefix))
        });
        if let Some((second, other)) = overlapping {
            return Err(GraphError::PatternConflict {
                first: (*first).clone(),
                first_pattern: one.expression.clone(),
                second: (*second).clone(),
                second_pattern: other.expression.clone(),
            });
        }
        let taken = sorted.iter().filter(|m| m.id != **first).find_map(|m| {
            let name = m.named_permissions.keys().find(|n| one.matches(n))?;
            Some((name, &m.id))
        });
        if let Some((name, holder)) = taken {
            return Err(GraphError::PatternTakesName {
                plugin: (*first).clone(),
                pattern: one.expression.clone(),
                permission: name.clone(),
                holder: holder.clone(),
            });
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

/// Fails if two plugins claim the weather ticks or the minecarts, each of which one plugin
/// holds for all worlds. The result does not depend on the order of `plugins`.
///
/// # Errors
///
/// The first two in plugin-ID order that claim the same.
pub fn sole_conflicts(plugins: &[&Manifest]) -> Result<(), GraphError> {
    type Claim = (&'static str, fn(&Manifest) -> bool);
    let claims: [Claim; 2] = [
        ("weather ticks", |m| m.weather_ticks),
        ("minecarts", |m| m.minecarts),
    ];
    for (claim, claimed) in claims {
        if let Some((first, second)) = two(plugins, claimed) {
            return Err(GraphError::SoleConflict {
                claim,
                first,
                second,
            });
        }
    }
    Ok(())
}

/// The first two plugins in ID order that `claims` says so of.
fn two(plugins: &[&Manifest], claims: fn(&Manifest) -> bool) -> Option<(PluginId, PluginId)> {
    let mut claimants: Vec<&PluginId> = plugins
        .iter()
        .filter(|m| claims(m))
        .map(|m| &m.id)
        .collect();
    claimants.sort();
    match claimants.as_slice() {
        [first, second, ..] => Some(((*first).clone(), (*second).clone())),
        _ => None,
    }
}
