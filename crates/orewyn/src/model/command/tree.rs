//! The tree of the commands that a sender may run, and completions.

use super::matching::fits;
use super::{ArgKind, CommandSpec, Part, words};

/// What a node of the tree is.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NodeKind {
    /// A fixed word, a command name among them.
    Literal(String),
    /// A typed argument.
    Arg {
        /// Its name.
        name: String,
        /// What it accepts.
        kind: ArgKind,
    },
}

/// A node of the command tree.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    /// What it is.
    pub kind: NodeKind,
    /// Whether the line may end here.
    pub executable: bool,
    /// What may follow.
    pub children: Vec<Node>,
}

impl Node {
    fn new(kind: NodeKind) -> Self {
        Self {
            kind,
            executable: false,
            children: Vec::new(),
        }
    }

    fn add(&mut self, parts: &[Part]) {
        let Some((first, rest)) = parts.split_first() else {
            self.executable = true;
            return;
        };
        let kind = match first {
            Part::Literal(l) => NodeKind::Literal(l.clone()),
            Part::Arg { name, kind } => NodeKind::Arg {
                name: name.clone(),
                kind: kind.clone(),
            },
        };
        let at = self.children.iter().position(|c| c.kind == kind);
        let at = at.unwrap_or_else(|| {
            self.children.push(Self::new(kind));
            self.children.len() - 1
        });
        if let Some(child) = self.children.get_mut(at) {
            child.add(rest);
        }
    }
}

/// The nodes of the root: one for each name and alias of each command.
#[must_use]
pub fn tree(specs: &[CommandSpec]) -> Vec<Node> {
    let mut out = Vec::new();
    for spec in specs {
        for name in std::iter::once(&spec.name).chain(&spec.aliases) {
            let mut node = Node::new(NodeKind::Literal(name.clone()));
            for syntax in &spec.syntaxes {
                node.add(syntax);
            }
            out.push(node);
        }
    }
    out
}

/// Completions of the last word of a line.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Suggestions {
    /// The character at which the replaced word starts.
    pub start: usize,
    /// How many characters it replaces.
    pub length: usize,
    /// The words, sorted and without repeats.
    pub items: Vec<String>,
}

fn choices(kind: &ArgKind, players: &[String]) -> Vec<String> {
    let with = |extra: &[&str]| {
        players
            .iter()
            .cloned()
            .chain(extra.iter().map(|s| (*s).to_owned()))
            .collect()
    };
    match kind {
        ArgKind::Bool => vec!["true".into(), "false".into()],
        ArgKind::Choice(c) => c.clone(),
        ArgKind::Player => with(&["@p", "@s"]),
        ArgKind::Players => with(&["@a", "@p", "@s"]),
        ArgKind::Position | ArgKind::BlockPos => vec!["~".into()],
        ArgKind::Word
        | ArgKind::Text
        | ArgKind::Int { .. }
        | ArgKind::Block
        | ArgKind::BlockPredicate
        | ArgKind::Structure
        | ArgKind::Biome
        | ArgKind::Poi => Vec::new(),
    }
}

/// The nodes that follow the typed words.
fn follow<'a>(nodes: Vec<&'a Node>, typed: &[(usize, &str)]) -> Vec<&'a Node> {
    let mut at = nodes;
    let mut skip = 0;
    for (i, (_, word)) in typed.iter().enumerate() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let next: Vec<&Node> = at
            .iter()
            .filter(|n| match &n.kind {
                NodeKind::Literal(l) => l == word,
                NodeKind::Arg { kind, .. } => fits(kind, word),
            })
            .copied()
            .collect();
        // A position is three words and one node.
        let position = next.iter().any(|n| {
            matches!(
                &n.kind,
                NodeKind::Arg {
                    kind: ArgKind::Position | ArgKind::BlockPos,
                    ..
                }
            )
        });
        if position {
            if i + 2 >= typed.len() {
                return Vec::new();
            }
            skip = 2;
        }
        at = next.iter().flat_map(|n| &n.children).collect();
    }
    at
}

/// Completes the last word of `line`, which may start with `/`. `players` are
/// the names of the players online.
#[must_use]
pub fn suggest(specs: &[CommandSpec], players: &[String], line: &str) -> Suggestions {
    let body = line.strip_prefix('/').unwrap_or(line);
    let mut typed = words(body);
    let partial = if body.ends_with(' ') || body.is_empty() {
        ""
    } else {
        typed.pop().map_or("", |(_, w)| w)
    };
    let roots = tree(specs);
    let items: Vec<String> = follow(roots.iter().collect(), &typed)
        .into_iter()
        .flat_map(|n| match &n.kind {
            NodeKind::Literal(l) => vec![l.clone()],
            NodeKind::Arg { kind, .. } => choices(kind, players),
        })
        .filter(|s| s.to_lowercase().starts_with(&partial.to_lowercase()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let length = partial.chars().count();
    Suggestions {
        start: line.chars().count() - length,
        length,
        items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::command::parse_syntax;

    fn specs() -> Vec<CommandSpec> {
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

    #[test]
    fn the_last_word_is_completed() {
        let players = ["Ann".to_owned()];
        let get = |line| suggest(&specs(), &players, line);
        assert_eq!(get("/ar").items, ["arena"]);
        assert_eq!(get("/arena join ").items, ["blue", "red"]);
        let who = get("/arena kick a");
        assert_eq!(
            (who.start, who.length, who.items),
            (12, 1, vec!["Ann".to_owned()])
        );
        assert_eq!(get("/arena nope ").items, Vec::<String>::new());
    }

    #[test]
    fn syntaxes_share_the_first_words_in_the_tree() {
        let roots = tree(&specs());
        assert_eq!(roots.len(), 2);
        assert_eq!(roots.first().map(|r| r.children.len()), Some(2));
    }
}
