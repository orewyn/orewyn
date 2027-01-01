//! `/instance`, which the proxy provides and runs itself: no instance behind it
//! sees the line
//! ([ADR-3424](../../../../docs/adr/ADR-3424-the-proxy-provides-the-instance-command.md)).

use crate::model::Text;
use crate::model::command::{ArgKind, CommandSpec, Node, Part, Suggestions, restrict};
use crate::model::command::{suggest, tree};
use crate::protocol::Uuid;

use crate::edge::context::EdgeContext;
use crate::edge::sessions::Listed;
use crate::edge::states::proxy_commands;

/// The command, without its `/`.
pub(crate) const NAME: &str = "instance";

/// The operator level that the command needs.
fn level(ctx: &EdgeContext) -> u8 {
    ctx.shared.command_level(NAME, 2)
}

/// Whether the proxy takes the command from `player`.
pub(crate) fn may(ctx: &EdgeContext, player: Uuid) -> bool {
    proxy_commands::may(ctx, player, NAME, level(ctx))
}

/// The command as [`suggest`] and [`tree`] read it.
fn spec(level: u8, name: ArgKind, asks: bool) -> CommandSpec {
    let arg = |called: &str, kind, asks| Part::Arg {
        name: called.to_owned(),
        kind,
        asks,
    };
    let name = arg("name", name, asks);
    let targets = arg("targets", ArgKind::Players, false);
    CommandSpec {
        name: NAME.to_owned(),
        aliases: Vec::new(),
        level,
        description: String::new(),
        syntaxes: vec![vec![name.clone()], vec![name, targets]],
    }
}

/// The node of the command tree. The client asks the proxy for the names.
pub(crate) fn node(ctx: &EdgeContext) -> Vec<Node> {
    let level = level(ctx);
    let mut nodes = tree(&[spec(level, ArgKind::Word, true)]);
    // While only operators may use it, a client asks before a click runs it.
    if level > 0 {
        restrict(&mut nodes, &[]);
    }
    nodes
}

/// The words after the command, when `line` is it and `player` may use it.
fn words<'a>(ctx: &EdgeContext, player: Uuid, line: &'a str) -> Option<Vec<&'a str>> {
    let mut words = line.strip_prefix('/').unwrap_or(line).split(' ');
    (words.next() == Some(NAME) && may(ctx, player))
        .then(|| words.filter(|w| !w.is_empty()).collect())
}

/// Runs `line` for `player` and returns the answer, or `None` for a line that
/// is not the proxy's.
pub(crate) fn run(ctx: &EdgeContext, player: Uuid, line: &str) -> Option<Text> {
    let answer = match words(ctx, player, line)?.as_slice() {
        [to] => moved(ctx, player, to, "@s"),
        [to, targets] => moved(ctx, player, to, targets),
        _ => Err("Usage: /instance <name> [<targets>]".to_owned()),
    };
    Some(Text::plain(answer.unwrap_or_else(|why| why)))
}

/// Asks the connections of the players that `targets` names to move to `to`,
/// and says so. Each of those players hears how it went.
fn moved(ctx: &EdgeContext, by: Uuid, to: &str, targets: &str) -> Result<String, String> {
    let players = ctx.shared.sessions.players();
    let chosen = named(&players, by, targets)?;
    let who = match chosen.as_slice() {
        [] => return Err("No player was found".to_owned()),
        [one] => one.name.clone(),
        many => format!("{} players", many.len()),
    };
    for player in chosen {
        ctx.shared.sessions.ask(player.id, to);
    }
    Ok(format!("Asked the proxy to move {who} to {to}"))
}

/// The players that `targets` means: a name or UUID, `@s` and `@p` for the
/// sender, `@a` for everyone on the sender's instance. The proxy has no
/// entities, so it takes no other selector.
fn named<'a>(players: &'a [Listed], by: Uuid, targets: &str) -> Result<Vec<&'a Listed>, String> {
    let here = players.iter().find(|p| p.id == by).map(|p| &p.instance);
    let chosen: fn(&Listed, Uuid, Option<&String>, &str) -> bool = match targets {
        "@s" | "@p" => |p, by, _, _| p.id == by,
        "@a" => |p, _, here, _| here == Some(&p.instance),
        t if t.starts_with('@') => {
            return Err("The proxy takes a player's name, @s, @p or @a".to_owned());
        }
        _ => |p, _, _, word| p.name.eq_ignore_ascii_case(word) || p.id.to_string() == word,
    };
    Ok(players
        .iter()
        .filter(|p| chosen(p, by, here, targets))
        .collect())
}

/// The completions of `line`, or `None` for a line that is not the proxy's.
pub(crate) fn complete(ctx: &EdgeContext, player: Uuid, line: &str) -> Option<Suggestions> {
    words(ctx, player, line)?;
    let names = ArgKind::Choice(ctx.shared.instance_names());
    let players: Vec<String> = ctx
        .shared
        .sessions
        .players()
        .into_iter()
        .map(|p| p.name)
        .collect();
    Some(suggest(&[spec(level(ctx), names, false)], &players, line))
}
