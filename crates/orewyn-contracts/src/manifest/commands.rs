//! The commands that a plugin declares in its code, and the
//! `[named-permissions]` table of its manifest
//! ([ADR-0187](../../../../docs/adr/ADR-0187-commands-are-declared-in-code.md)).

use crate::model::command::{Part, Syntax, parse_optional, parse_syntax};
use serde::Deserialize;

mod named;
mod pattern;
mod permissions;

pub use named::NamedPermission;
pub use pattern::PermissionPattern;
pub(super) use pattern::patterns;

pub(super) use permissions::check_permissions;
use permissions::permission;

use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

/// The event that a plugin with commands reacts to.
const COMMAND_EVENT: &str = "orewyn:player/command";
/// The event that a plugin which completes arguments reacts to.
const SUGGEST_EVENT: &str = "orewyn:player/command-suggest";
/// The greatest operator level that a command names.
const MAX_LEVEL: u8 = 4;

/// One way to write a command of a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSyntax {
    /// The text of the declaration, one space between its words. The host
    /// sends it back with each command that matched it.
    pub pattern: String,
    /// What follows the name.
    pub syntax: Syntax,
    /// How many optional arguments of the declaration this way leaves out.
    pub omitted: usize,
    /// The named permission that a permission plugin allows or denies.
    pub permission: String,
    /// Whether everyone may run it where nothing else is said: it names no level and no
    /// permission, though ways with its words may.
    pub open: bool,
    /// Whether standard input and RCON are refused.
    pub needs_player: bool,
    /// The name that this way is another name for, if the code declares it as an alias.
    pub alias_of: Option<String>,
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
pub struct CodeCommand {
    pub plugin: String,
    syntax: String,
    #[serde(default)]
    level: u8,
    #[serde(default)]
    permission: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    needs_player: bool,
    /// The arguments that the plugin completes itself.
    #[serde(default)]
    suggests: Vec<String>,
    /// The name of the method's pattern, on a line that writes it under an alias.
    #[serde(default)]
    alias_of: Option<String>,
}

fn invalid(id: &PluginId, reason: String) -> ManifestError {
    ManifestError::Invalid {
        plugin: id.to_string(),
        reason,
    }
}

/// The more specific of two syntaxes sorts first, so that `set <n:word>` wins
/// over `<n:word>` whatever order the code declares them in.
fn specificity(s: &CommandSyntax) -> (Vec<u8>, &str) {
    use crate::model::command::ArgKind as K;
    let rank = |p: &Part| match p {
        Part::Literal(_) => 0,
        Part::Arg { kind, .. } => match kind {
            K::Choice(_) => 1,
            K::Int { .. }
            | K::Decimal { .. }
            | K::Duration
            | K::Bool
            | K::Angle
            | K::IntRange
            | K::FloatRange
            | K::Uuid => 2,
            K::Position | K::BlockPos | K::Rotation | K::Vec2 | K::ColumnPos => 3,
            K::Player | K::Players | K::Entity | K::Entities => 4,
            K::Word
            | K::Block
            | K::BlockPredicate
            | K::Structure
            | K::Biome
            | K::Poi
            | K::Item
            | K::World
            | K::OfflinePlayer
            | K::Swizzle
            | K::Id
            | K::Resource(_)
            | K::ResourceOrTag(_)
            | K::Quoted
            | K::Component
            | K::Nbt
            | K::NbtTag
            | K::NbtPath
            | K::ItemPredicate
            | K::Slot
            | K::Slots
            | K::Particle
            | K::ScoreHolder
            | K::ScoreHolders => 5,
            K::Text | K::Message => 6,
        },
    };
    (s.syntax.iter().map(rank).collect(), &s.pattern)
}

/// Marks the arguments that the plugin completes; gives back one that there is not.
fn mark_suggested<'a>(syntax: &mut Syntax, suggests: &'a [String]) -> Result<(), &'a str> {
    for wanted in suggests {
        let found = syntax.iter_mut().find_map(|p| match p {
            Part::Arg { name, asks, .. } if name == wanted => Some(asks),
            _ => None,
        });
        *found.ok_or(wanted.as_str())? = true;
    }
    Ok(())
}

/// What follows the name in a declaration, and how many of its parts must be typed.
fn syntax_of(
    manifest: &Manifest,
    pattern: &str,
    rest: &str,
    suggests: &[String],
) -> Result<(Syntax, usize), ManifestError> {
    let fail = |why: String| invalid(&manifest.id, format!("command `{pattern}`{why}"));
    let (mut syntax, required) = parse_optional(rest).map_err(|e| fail(format!(": {e}")))?;
    mark_suggested(&mut syntax, suggests)
        .map_err(|arg| fail(format!(" has no argument `{arg}` to complete")))?;
    Ok((syntax, required))
}

/// Adds a way to write a command for each number of optional arguments that a sender may
/// give; `whole` has all of them.
fn add_ways(
    manifest: &mut Manifest,
    name: &str,
    description: &str,
    whole: &CommandSyntax,
    required: usize,
) -> Result<(), ManifestError> {
    let decl = manifest.commands.entry(name.to_owned()).or_default();
    if decl.description.is_empty() {
        description.clone_into(&mut decl.description);
    }
    for length in required..=whole.syntax.len() {
        let syntax = whole.syntax.get(..length).unwrap_or_default().to_vec();
        if decl.syntaxes.iter().any(|s| s.syntax == syntax) {
            let pattern = &whole.pattern;
            return Err(invalid(
                &manifest.id,
                format!("the command `{pattern}` is declared twice"),
            ));
        }
        decl.syntaxes.push(CommandSyntax {
            omitted: whole.syntax.len() - length,
            syntax,
            ..whole.clone()
        });
    }
    decl.syntaxes
        .sort_by(|a, b| specificity(a).cmp(&specificity(b)));
    Ok(())
}

/// Adds one command of the code to its manifest.
pub fn declare(manifest: &mut Manifest, command: &CodeCommand) -> Result<(), ManifestError> {
    let pattern = command
        .syntax
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (name, rest) = pattern.split_once(' ').unwrap_or((&pattern, ""));
    // The words after the name may have capitals or be `*`; the name may not.
    let bad_name = !matches!(parse_syntax(name).as_deref(), Ok([Part::Literal(_)]))
        || name == "*"
        || name.bytes().any(|b| b.is_ascii_uppercase());
    if bad_name {
        return Err(invalid(
            &manifest.id,
            format!("`{name}` cannot be the name of a command"),
        ));
    }
    let (syntax, required) = syntax_of(manifest, &pattern, rest, &command.suggests)?;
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
    let (permission, open) = permission(manifest, command, name, &syntax)?;
    let way = CommandSyntax {
        pattern: pattern.clone(),
        syntax,
        omitted: 0,
        permission,
        open,
        needs_player: command.needs_player,
        alias_of: command.alias_of.clone(),
    };
    add_ways(manifest, name, &command.description, &way, required)?;
    if !command.suggests.is_empty() {
        let events = &mut manifest.events;
        events.entry(SUGGEST_EVENT.to_owned()).or_default().react = true;
    }
    manifest
        .events
        .entry(COMMAND_EVENT.to_owned())
        .or_default()
        .react = true;
    Ok(())
}
