//! The commands that a proxy provides and runs itself, `/instance` and
//! `/proxy-version`: no instance behind it sees their lines.

use crate::model::command::{Node, Suggestions};
use crate::model::{ClientAction, Text};
use crate::protocol::generated::play::clientbound::Commands;
use crate::protocol::{Uuid, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, payload};
use crate::edge::states::{commands, instance, proxy_version, world};

/// Whether the proxy takes its command `name`, which needs `level` where no plugin says,
/// from `player`.
pub(crate) fn may(ctx: &EdgeContext, player: Uuid, name: &str, level: u8) -> bool {
    // Only the edges of a proxy have the name of a game instance.
    let by_level = ctx.settings.access.level(player) >= level;
    ctx.game.is_some()
        && ctx.shared.has_command(name)
        && ctx.shared.sessions.may(player, name, by_level)
}

/// Takes a line or a request for completions of a player on a game instance.
/// Returns whether it was the proxy's, and so goes no further.
pub(crate) async fn take(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    player: Uuid,
    action: &ClientAction,
) -> Result<bool, EdgeError> {
    match action {
        ClientAction::Command(typed) => {
            let Some(answers) = run(ctx, player, &typed.line) else {
                return Ok(false);
            };
            for answer in &answers {
                world::message(io, answer).await?;
            }
        }
        ClientAction::Suggest { id, line } => {
            let Some(found) = complete(ctx, player, line) else {
                return Ok(false);
            };
            commands::suggestions(io, *id, &found).await?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Runs `line` for `player` and returns the answers, or `None` for a line that
/// is not the proxy's.
pub(crate) fn run(ctx: &EdgeContext, player: Uuid, line: &str) -> Option<Vec<Text>> {
    if proxy_version::takes(ctx, player, line) {
        return Some(proxy_version::run(ctx, line));
    }
    instance::run(ctx, player, line).map(|answer| vec![answer])
}

/// The completions of `line`, or `None` for a line that is not the proxy's.
pub(crate) fn complete(ctx: &EdgeContext, player: Uuid, line: &str) -> Option<Suggestions> {
    // `/proxy-version` has no arguments to complete, and an instance is not asked.
    if line.contains(' ') && proxy_version::takes(ctx, player, line) {
        return Some(Suggestions::default());
    }
    instance::complete(ctx, player, line)
}

/// The nodes of the command tree that `player` has from the proxy.
fn nodes(ctx: &EdgeContext, player: Uuid) -> Vec<Node> {
    let mut nodes = proxy_version::node(ctx, player);
    if instance::may(ctx, player) {
        nodes.extend(instance::node(ctx));
    }
    nodes
}

/// Puts the commands into the tree that an instance sent, over its own of the
/// same names.
pub(crate) fn with(ctx: &EdgeContext, player: Uuid, mut roots: Vec<Node>) -> Vec<Node> {
    let ours = nodes(ctx, player);
    roots.retain(|root| ours.iter().all(|o| o.kind != root.kind));
    roots.extend(ours);
    roots
}

/// The tree of an external instance with the commands in it, or `None` when it
/// stays as the instance sent it.
pub(crate) fn in_tree(
    ctx: &EdgeContext,
    player: Uuid,
    mut tree: Commands,
) -> Result<Option<Vec<u8>>, EdgeError> {
    ctx.shared.sessions.heard(player);
    let ours = nodes(ctx, player);
    if ours.is_empty() {
        return Ok(None);
    }
    commands::add(&mut tree, &ours)?;
    Ok(Some(payload(&tree)))
}
