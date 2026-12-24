//! Completions of what a sender types.

use super::fits::fits;
use super::{ArgKind, CommandSpec, Node, NodeKind, Redirect, tree, words};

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
        ArgKind::Entity | ArgKind::Entities => with(&["@a", "@e", "@n", "@p", "@r", "@s"]),
        ArgKind::Position | ArgKind::BlockPos | ArgKind::Rotation => vec!["~".into()],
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

/// What may follow `node`.
fn after<'a>(node: &'a Node, roots: &'a [Node]) -> Vec<&'a Node> {
    let execute = |r: &&Node| r.kind == NodeKind::Literal("execute".to_owned());
    match node.redirect {
        None => node.children.iter().collect(),
        Some(Redirect::Root) => roots.iter().collect(),
        Some(Redirect::Execute) => roots
            .iter()
            .filter(execute)
            .flat_map(|r| &r.children)
            .collect(),
    }
}

/// The nodes that follow the typed words.
fn follow<'a>(roots: &'a [Node], typed: &[(usize, &str)]) -> Vec<&'a Node> {
    let mut at: Vec<&Node> = roots.iter().collect();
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
        let rotation = next.iter().any(|n| {
            matches!(
                &n.kind,
                NodeKind::Arg {
                    kind: ArgKind::Rotation,
                    ..
                }
            )
        });
        let extra = if position { 2 } else { usize::from(rotation) };
        if i + extra >= typed.len() {
            return Vec::new();
        }
        skip = extra;
        at = next.iter().flat_map(|n| after(n, roots)).collect();
    }
    at
}

/// Completes the last word of `line`, which may start with `/`. `players` are
/// the names of the players that the sender is told are online.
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
    let items: Vec<String> = follow(&roots, &typed)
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
}
