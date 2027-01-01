//! `/proxy-version`, which the proxy provides and answers itself with what it
//! runs ([ADR-3426](../../../../docs/adr/ADR-3426-the-proxy-provides-the-proxy-version-command.md)).

use crate::model::Text;
use crate::model::command::{CommandSpec, Node, PROXY_VERSION as NAME, restrict, tree};
use crate::protocol::Uuid;
use orewyn_model::version;

use crate::edge::context::EdgeContext;
use crate::edge::states::proxy_commands;

/// The operator level that the command needs.
fn level(ctx: &EdgeContext) -> u8 {
    ctx.shared.command_level(NAME, 0)
}

/// Whether the proxy takes the command from `player`.
fn may(ctx: &EdgeContext, player: Uuid) -> bool {
    proxy_commands::may(ctx, player, NAME, level(ctx))
}

/// Whether `line` is the command and `player` may use it.
pub(crate) fn takes(ctx: &EdgeContext, player: Uuid, line: &str) -> bool {
    let line = line.strip_prefix('/').unwrap_or(line);
    line.split(' ').next() == Some(NAME) && may(ctx, player)
}

/// The node of the command tree, for a player who may use it.
pub(crate) fn node(ctx: &EdgeContext, player: Uuid) -> Vec<Node> {
    if !may(ctx, player) {
        return Vec::new();
    }
    let level = level(ctx);
    let mut nodes = tree(&[CommandSpec {
        name: NAME.to_owned(),
        aliases: Vec::new(),
        level,
        description: String::new(),
        syntaxes: vec![Vec::new()],
    }]);
    // While only operators may use it, a client asks before a click runs it.
    if level > 0 {
        restrict(&mut nodes, &[]);
    }
    nodes
}

/// The lines that answer `line`.
pub(crate) fn run(ctx: &EdgeContext, line: &str) -> Vec<Text> {
    if line.trim_end().contains(' ') {
        return vec![Text::plain(format!("Usage: /{NAME}"))];
    }
    // Every crate has the version of the workspace.
    version::lines(env!("CARGO_PKG_VERSION"), ctx.shared.commit())
        .map(Text::plain)
        .into()
}
