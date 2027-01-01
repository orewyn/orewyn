//! One command grammar for the built-in commands, plugin commands and the
//! console: a syntax is words and typed arguments, such as
//! `ban <player:player> <reason:text>`. The same grammar checks what was typed,
//! builds the tree that a client gets and completes what a sender types
//! ([ADR-0157](../../../../docs/adr/ADR-0157-one-command-registry.md)).

mod execute;
mod fits;
mod free_text;
mod kind;
mod matching;
mod parse;
mod signable;
mod suggest;
mod tree;

pub use execute::{Chain, Op, Step, parse_chain};
#[cfg(feature = "instance")]
pub use fits::{bounds_of, end_at, snbt_tag, snbt_value};
pub use fits::{selector_at, ticks};
pub use free_text::has_free_text;
pub use kind::{ArgKind, REGISTRIES};
pub use matching::{Invocation, Mismatch, matches};
pub use parse::{SyntaxError, parse_optional, parse_syntax, usage};
pub use signable::message_argument;
pub use suggest::{Completing, Suggestions, completing, suggest};
pub use tree::{Node, NodeKind, Redirect, restrict, tree};

/// `/proxy-version`, which only a proxy has.
pub const PROXY_VERSION: &str = "proxy-version";

/// The commands that a proxy provides and no instance has
/// ([ADR-3413](../../../../../docs/adr/ADR-3413-the-commands-that-orewyn-provides.md)).
pub const PROXY_COMMANDS: [&str; 2] = ["instance", PROXY_VERSION];

/// What plugins say of the proxy's commands to one player, by name.
pub type ProxySaid = std::collections::BTreeMap<String, bool>;

/// The names of the commands that operate an instance, which stay when `vanilla:commands`
/// turns off the commands that change a game. A plugin may take each of them, as it may
/// take any other name ([ADR-3414](../../../../docs/adr/ADR-3414-a-plugin-takes-any-name.md)).
pub const OPERATING: [&str; 20] = [
    "backup",
    "ban",
    "ban-ip",
    "banlist",
    "deop",
    "help",
    "kick",
    "list",
    "op",
    "pardon",
    "pardon-ip",
    "pregenerate",
    "profiler",
    "save-all",
    "save-off",
    "save-on",
    "setidletimeout",
    "stop",
    "transfer",
    "whitelist",
];

/// One step of a syntax.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Part {
    /// A fixed word.
    Literal(String),
    /// A typed argument.
    Arg {
        /// The name that the command reads it by.
        name: String,
        /// What it accepts.
        kind: ArgKind,
        /// Whether the command's own plugin completes it.
        asks: bool,
    },
}

/// One way to write a command, after its name.
pub type Syntax = Vec<Part>;

/// A command and every way to write it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CommandSpec {
    /// The name, without `/`.
    pub name: String,
    /// Other names for it, such as `tp`.
    pub aliases: Vec<String>,
    /// The operator level that the sender needs, 0 for everyone.
    pub level: u8,
    /// One line about it, for `help`.
    pub description: String,
    /// The ways to write it. An empty syntax is the name alone.
    pub syntaxes: Vec<Syntax>,
}

impl CommandSpec {
    /// Whether `word` is the name or an alias.
    #[must_use]
    pub fn is_called(&self, word: &str) -> bool {
        self.name == word || self.aliases.iter().any(|a| a == word)
    }
}

/// The words of a line with the byte at which each starts.
fn words(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut at = 0;
    for piece in line.split(' ') {
        if !piece.is_empty() {
            out.push((at, piece));
        }
        at += piece.len() + 1;
    }
    out
}

/// The command that the tests of the tree and of the completion share.
#[cfg(test)]
fn arena() -> Vec<CommandSpec> {
    vec![CommandSpec {
        name: "arena".into(),
        aliases: vec!["a".into()],
        level: 0,
        description: String::new(),
        syntaxes: ["join <team:red|blue>", "kick <who:player>"]
            .iter()
            .filter_map(|s| parse_syntax(s).ok())
            .collect(),
    }]
}
