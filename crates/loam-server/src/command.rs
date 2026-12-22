//! The seam between a remote console and the commands it runs. RCON calls
//! [`CommandExecutor`]; the command tree of milestone 0.2.4 will implement it,
//! and [`BuiltinCommands`] stands in until then
//! ([ADR 0172](../../../docs/adr/0172-rcon-and-the-command-executor-seam.md)).

use std::sync::Arc;

use loam_kernel::KernelStats;
use tokio_util::sync::CancellationToken;

/// Runs a command from a console and answers with text.
pub trait CommandExecutor: Send + Sync {
    /// Runs one line, with or without a leading `/`.
    fn execute(&self, line: &str) -> String;
}

/// The commands that the instance can carry out without a command tree.
///
/// `ponytail:` three commands and no arguments. Upgrade path: the command tree
/// of 0.2.4 implements [`CommandExecutor`] and replaces this.
pub struct BuiltinCommands {
    stats: Arc<KernelStats>,
    max_players: u32,
    stop: CancellationToken,
}

impl BuiltinCommands {
    /// `stop` cancels `stop`; `list` reads `stats`.
    #[must_use]
    pub const fn new(stats: Arc<KernelStats>, max_players: u32, stop: CancellationToken) -> Self {
        Self {
            stats,
            max_players,
            stop,
        }
    }
}

impl CommandExecutor for BuiltinCommands {
    fn execute(&self, line: &str) -> String {
        let line = line.trim();
        match line.strip_prefix('/').unwrap_or(line) {
            "help" => {
                "help: show this text\nlist: the players online\nstop: stop the instance".to_owned()
            }
            "list" => {
                let names = self.stats.player_names();
                format!(
                    "There are {} of a max of {} players online: {}",
                    names.len(),
                    self.max_players,
                    names.join(", ")
                )
            }
            "stop" => {
                self.stop.cancel();
                "Stopping the server".to_owned()
            }
            other => format!("Unknown command: {other}. Type help for the list."),
        }
    }
}
