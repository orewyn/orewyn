//! The `[commands]` and `[named-permissions]` tables of a manifest
//! ([ADR 0206](../../../../docs/adr/0206-one-command-registry.md)).

use std::collections::BTreeMap;

use loam_model::command::{RESERVED, Syntax, parse_syntax};
use serde::Deserialize;

use crate::error::ManifestError;
use crate::id::PluginId;

/// The event that a plugin with commands reacts to.
const COMMAND_EVENT: &str = "loam:player/command";

/// A command of a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDecl {
    /// One line about it, for `help`.
    pub description: String,
    /// The named permission that its sender needs; `None` for everyone.
    pub permission: Option<String>,
    /// The ways to write it.
    pub syntaxes: Vec<Syntax>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCommand {
    #[serde(default)]
    description: String,
    permission: Option<String>,
    #[serde(default)]
    syntax: Vec<String>,
}

/// Checks the two tables of one plugin.
pub(super) fn build(
    id: &PluginId,
    raw: BTreeMap<String, RawCommand>,
    levels: &BTreeMap<String, u8>,
    subscribes: bool,
) -> Result<BTreeMap<String, CommandDecl>, ManifestError> {
    let fail = |reason: String| ManifestError::Invalid {
        plugin: id.to_string(),
        reason,
    };
    let vendor = id.to_string();
    let vendor = vendor.split(':').next().unwrap_or_default();
    for (name, level) in levels {
        if name
            .split_once(':')
            .is_none_or(|(v, p)| v != vendor || p.is_empty())
        {
            return Err(fail(format!(
                "the permission `{name}` must be `{vendor}:name`"
            )));
        }
        if *level > 4 {
            return Err(fail(format!(
                "`{name}` needs level {level}; a level is 0 to 4"
            )));
        }
    }
    if !raw.is_empty() && !subscribes {
        return Err(fail(format!(
            "a plugin with commands subscribes to `{COMMAND_EVENT}`"
        )));
    }
    raw.into_iter()
        .map(|(name, c)| {
            let ok = matches!(parse_syntax(&name).as_deref(), Ok([_])) && !name.starts_with('<');
            if !ok || RESERVED.contains(&name.as_str()) {
                return Err(fail(format!("`{name}` cannot be the name of a command")));
            }
            if let Some(p) = &c.permission
                && !levels.contains_key(p)
            {
                return Err(fail(format!(
                    "the command `{name}` needs `{p}`, which `named-permissions` does not list"
                )));
            }
            let mut texts = c.syntax;
            if texts.is_empty() {
                texts.push(String::new());
            }
            let syntaxes = texts
                .iter()
                .map(|s| parse_syntax(s).map_err(|e| fail(format!("command `{name}`: {e}"))))
                .collect::<Result<_, _>>()?;
            let decl = CommandDecl {
                description: c.description,
                permission: c.permission,
                syntaxes,
            };
            Ok((name, decl))
        })
        .collect()
}
