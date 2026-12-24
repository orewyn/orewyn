//! The commands that a plugin declares in its code, and the
//! `[named-permissions]` table of its manifest
//! ([ADR 0280](../../../../docs/adr/0280-commands-are-declared-in-code.md)).

use std::collections::BTreeMap;

use crate::model::command::{Part, RESERVED, Syntax, parse_syntax};
use serde::Deserialize;

use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

/// The event that a plugin with commands reacts to.
const COMMAND_EVENT: &str = "orewyn:player/command";
/// The greatest operator level.
const MAX_LEVEL: u8 = 4;

/// One way to write a command of a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSyntax {
    /// The text of the declaration, one space between its words. The host
    /// sends it back with each command that matched it.
    pub pattern: String,
    /// What follows the name.
    pub syntax: Syntax,
    /// The named permission that the sender needs; `None` for everyone.
    pub permission: Option<String>,
    /// Whether standard input and RCON are refused.
    pub needs_player: bool,
}

/// A command of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandDecl {
    /// One line about it, for `help`.
    pub description: String,
    /// The ways to write it, the most specific first.
    pub syntaxes: Vec<CommandSyntax>,
}

/// One line of the `orewyn:commands` section: a `#[orewyn::command]` method.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CodeCommand {
    pub(crate) plugin: String,
    syntax: String,
    #[serde(default)]
    level: u8,
    #[serde(default)]
    permission: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    needs_player: bool,
}

fn invalid(id: &PluginId, reason: String) -> ManifestError {
    ManifestError::Invalid {
        plugin: id.to_string(),
        reason,
    }
}

fn vendor(id: &PluginId) -> String {
    let id = id.to_string();
    id.split(':').next().unwrap_or_default().to_owned()
}

/// Checks the `[named-permissions]` table of one plugin.
pub(super) fn check_permissions(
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

/// The more specific of two syntaxes sorts first, so that `set <n:word>` wins
/// over `<n:word>` whatever order the code declares them in.
fn specificity(s: &CommandSyntax) -> (Vec<u8>, &str) {
    use crate::model::command::ArgKind as K;
    let rank = |p: &Part| match p {
        Part::Literal(_) => 0,
        Part::Arg { kind, .. } => match kind {
            K::Choice(_) => 1,
            K::Int { .. } | K::Bool => 2,
            K::Position | K::BlockPos | K::Rotation => 3,
            K::Player | K::Players | K::Entity | K::Entities => 4,
            K::Word | K::Block | K::BlockPredicate | K::Structure | K::Biome | K::Poi => 5,
            K::Text => 6,
        },
    };
    (s.syntax.iter().map(rank).collect(), &s.pattern)
}

/// The named permission of a command: the declared one, or one made from the
/// words of the command when it names only a level.
fn permission(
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
                "`{syntax}` needs `{name}`, which `named-permissions` does not list"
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

/// Adds one command of the code to its manifest.
pub(crate) fn declare(manifest: &mut Manifest, command: &CodeCommand) -> Result<(), ManifestError> {
    let pattern = command
        .syntax
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (name, rest) = pattern.split_once(' ').unwrap_or((&pattern, ""));
    let bad_name = !matches!(parse_syntax(name).as_deref(), Ok([Part::Literal(_)]));
    if bad_name || RESERVED.contains(&name) {
        return Err(invalid(
            &manifest.id,
            format!("`{name}` cannot be the name of a command"),
        ));
    }
    let syntax = parse_syntax(rest)
        .map_err(|e| invalid(&manifest.id, format!("command `{pattern}`: {e}")))?;
    let entities = |p: &Part| {
        use crate::model::command::ArgKind as K;
        matches!(
            p,
            Part::Arg {
                kind: K::Entity | K::Entities | K::Rotation,
                ..
            }
        )
    };
    if syntax.iter().any(entities) {
        // Issue 526 gives plugins these, with the values they arrive as.
        return Err(invalid(
            &manifest.id,
            format!("command `{pattern}`: a plugin takes no entity or rotation yet"),
        ));
    }
    let args: Vec<&String> = syntax
        .iter()
        .filter_map(|p| match p {
            Part::Arg { name, .. } => Some(name),
            Part::Literal(_) => None,
        })
        .collect();
    if args
        .iter()
        .enumerate()
        .any(|(i, a)| args.iter().take(i).any(|b| b == a))
    {
        return Err(invalid(
            &manifest.id,
            format!("command `{pattern}` has two arguments with one name"),
        ));
    }
    let words: Vec<&str> = std::iter::once(name)
        .chain(syntax.iter().map_while(|p| match p {
            Part::Literal(l) => Some(l.as_str()),
            Part::Arg { .. } => None,
        }))
        .collect();
    let permission = permission(manifest, command, &words)?;
    let decl = manifest.commands.entry(name.to_owned()).or_default();
    if decl.description.is_empty() {
        decl.description.clone_from(&command.description);
    }
    if decl.syntaxes.iter().any(|s| s.syntax == syntax) {
        return Err(invalid(
            &manifest.id,
            format!("the command `{pattern}` is declared twice"),
        ));
    }
    decl.syntaxes.push(CommandSyntax {
        pattern: pattern.clone(),
        syntax,
        permission,
        needs_player: command.needs_player,
    });
    decl.syntaxes
        .sort_by(|a, b| specificity(a).cmp(&specificity(b)));
    manifest
        .events
        .entry(COMMAND_EVENT.to_owned())
        .or_default()
        .react = true;
    Ok(())
}
