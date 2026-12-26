//! Who may run a command of a plugin.

use std::collections::BTreeMap;

use super::{CodeCommand, MAX_LEVEL, invalid};
use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

pub(super) fn vendor(id: &PluginId) -> String {
    let id = id.to_string();
    id.split(':').next().unwrap_or_default().to_owned()
}

/// Checks the `[named-permissions]` table of one plugin.
pub(in crate::plugin::manifest) fn check_permissions(
    id: &PluginId,
    levels: &BTreeMap<String, u8>,
) -> Result<(), ManifestError> {
    let vendor = vendor(id);
    for (name, level) in levels {
        if name
            .split_once(':')
            .is_none_or(|(v, p)| v != vendor || p.is_empty())
        {
            return Err(invalid(
                id,
                format!("the permission `{name}` must be `{vendor}:name`"),
            ));
        }
        if *level > MAX_LEVEL {
            return Err(invalid(
                id,
                format!("`{name}` needs level {level}; a level is 0 to 4"),
            ));
        }
    }
    Ok(())
}

/// The named permission of a command: the declared one, or one made from the
/// words of the command when it names only a level.
pub(super) fn permission(
    manifest: &mut Manifest,
    command: &CodeCommand,
    words: &[&str],
) -> Result<Option<String>, ManifestError> {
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
        if !manifest.named_permissions.contains_key(name) {
            return Err(fail(format!(
                "`{syntax}` needs `{}`, which `named-permissions` does not list",
                name.escape_default()
            )));
        }
        return Ok(Some(name.clone()));
    }
    if command.level == 0 {
        return Ok(None);
    }
    let name = format!("{}:command.{}", vendor(&manifest.id), words.join("."));
    let level = manifest
        .named_permissions
        .entry(name.clone())
        .or_insert(command.level);
    // Syntaxes that share their words share a permission, at the stricter level.
    *level = (*level).max(command.level);
    Ok(Some(name))
}
