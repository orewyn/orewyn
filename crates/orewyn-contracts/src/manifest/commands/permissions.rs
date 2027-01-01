//! Who may run a command of a plugin.

use std::collections::BTreeMap;

use super::{CodeCommand, MAX_LEVEL, NamedPermission, invalid};
use crate::model::command::Part;
use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

pub(in crate::manifest) fn vendor(id: &PluginId) -> String {
    let id = id.to_string();
    id.split(':').next().unwrap_or_default().to_owned()
}

/// Checks the `[named-permissions]` table of one plugin.
pub(in crate::manifest) fn check_permissions(
    id: &PluginId,
    named: &BTreeMap<String, NamedPermission>,
) -> Result<(), ManifestError> {
    let vendor = vendor(id);
    for name in named.keys() {
        if name
            .split_once(':')
            .is_none_or(|(v, p)| v != vendor || p.is_empty())
        {
            return Err(invalid(
                id,
                format!("the permission `{name}` must be `{vendor}:name`"),
            ));
        }
    }
    Ok(())
}

/// The named permission of a command: the declared one, or one made from its words. The
/// second value says that everyone may run it by default.
pub(super) fn permission(
    manifest: &mut Manifest,
    command: &CodeCommand,
    name: &str,
    rest: &[Part],
) -> Result<(String, bool), ManifestError> {
    let fail = |reason| invalid(&manifest.id, reason);
    let syntax = &command.syntax;
    if command.level > MAX_LEVEL {
        return Err(fail(format!("`{syntax}`: a level is 0 to 4")));
    }
    if let Some(name) = &command.permission {
        if command.level > 0 {
            return Err(fail(format!(
                "`{syntax}`: give `level` or `permission`, not both"
            )));
        }
        if !manifest.declares_permission(name) {
            return Err(fail(format!(
                "`{syntax}` needs `{name}`, which `named-permissions` does not list and no expression of `named-permission-patterns` matches"
            )));
        }
        return Ok((name.clone(), false));
    }
    // An alias has the permission of the name that it stands for.
    let words: Vec<&str> = std::iter::once(command.alias_of.as_deref().unwrap_or(name))
        .chain(rest.iter().map_while(|p| match p {
            Part::Literal(l) => Some(l.as_str()),
            Part::Arg { .. } => None,
        }))
        .collect();
    let name = format!("{}:command.{}", vendor(&manifest.id), words.join("."));
    let entry = manifest
        .named_permissions
        .entry(name.clone())
        .or_insert_with(|| NamedPermission::of_level(command.level));
    // Syntaxes that share their words share a permission, at the stricter level.
    entry.level = entry.level.max(command.level);
    if entry.description.is_empty() {
        command.description.clone_into(&mut entry.description);
    }
    Ok((name, command.level == 0))
}
