//! One command grammar for the built-in commands, plugin commands and the
//! console: a syntax is words and typed arguments, such as
//! `ban <player:player> <reason:text>`. The same grammar checks what was typed,
//! builds the tree that a client gets and completes what a sender types
//! ([ADR 0206](../../../../docs/adr/0206-one-command-registry.md)).

mod execute;
mod fits;
mod matching;
mod parse;
mod suggest;
mod tree;

pub use execute::{Chain, Op, Step, parse_chain};
pub use fits::ticks;
pub use matching::{Invocation, Mismatch, matches};
pub use parse::{SyntaxError, parse_optional, parse_syntax, usage};
pub use suggest::{Completing, Suggestions, completing, suggest};
pub use tree::{Node, NodeKind, Redirect, restrict, tree};

/// The names of the built-in commands and their aliases, which no plugin may
/// take. `time`, and the commands of later milestones, are reserved too.
pub const RESERVED: [&str; 59] = [
    "function",
    "return",
    "ban",
    "ban-ip",
    "banlist",
    "backup",
    "clear",
    "defaultgamemode",
    "deop",
    "dialog",
    "difficulty",
    "effect",
    "execute",
    "fill",
    "forceload",
    "gamemode",
    "gamerule",
    "instance",
    "give",
    "help",
    "kick",
    "list",
    "locate",
    "me",
    "msg",
    "op",
    "pardon",
    "pardon-ip",
    "place",
    "playsound",
    "pregenerate",
    "profiler",
    "recipe",
    "save-all",
    "save-off",
    "save-on",
    "say",
    "seed",
    "setblock",
    "setidletimeout",
    "setworldspawn",
    "spectate",
    "stop",
    "stopsound",
    "summon",
    "tag",
    "teleport",
    "tell",
    "tellraw",
    "test",
    "time",
    "title",
    "tp",
    "transfer",
    "w",
    "waypoint",
    "weather",
    "whitelist",
    "worldborder",
];

/// What an argument accepts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ArgKind {
    /// One word.
    Word,
    /// The rest of the line.
    Text,
    /// A whole number in a range.
    Int {
        /// The least value.
        min: i32,
        /// The greatest value.
        max: i32,
    },
    /// `true` or `false`.
    Bool,
    /// One player: a name or a selector.
    Player,
    /// Players: a name or a selector.
    Players,
    /// One entity: a player's name, a UUID or a selector.
    Entity,
    /// Entities: a player's name, a UUID or a selector.
    Entities,
    /// Yaw and pitch, each a number or `~` with an offset.
    Rotation,
    /// Three coordinates, each a number or `~` with an offset.
    Position,
    /// One of these words.
    Choice(Vec<String>),
    /// The position of a block: three coordinates, whole numbers or `~` with an offset.
    BlockPos,
    /// A block state, such as `oak_stairs[facing=east]`.
    Block,
    /// A block or a block tag, with the properties that must match.
    BlockPredicate,
    /// A structure or a structure tag.
    Structure,
    /// A biome or a biome tag.
    Biome,
    /// A point of interest type or a tag of them.
    Poi,
    /// A number with a fraction in a range.
    Decimal {
        /// The least value.
        min: f64,
        /// The greatest value.
        max: f64,
    },
    /// A time such as `90`, `4.5s` or `2d`, read as ticks.
    Duration,
    /// The ID of an item, such as `minecraft:stone`.
    Item,
    /// The ID of a world.
    World,
    /// One player by name, who may be offline.
    OfflinePlayer,
}

// The bounds of a decimal are finite, never `NaN`.
impl Eq for ArgKind {}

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
