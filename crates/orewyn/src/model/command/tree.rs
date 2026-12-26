//! The tree of the commands that a sender may run.

use super::{ArgKind, CommandSpec, Part};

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
        /// Whether the command's own plugin completes it.
        asks: bool,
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
    /// Where the line goes on from here, instead of children.
    pub redirect: Option<Redirect>,
    /// Whether a sender of level 0 may not use it, so that a client asks
    /// before a click runs a command through it.
    pub restricted: bool,
}

/// A node of the tree whose children follow another node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Redirect {
    /// Any command.
    Root,
    /// The next step of `execute`.
    Execute,
}

impl Node {
    pub(super) fn new(kind: NodeKind) -> Self {
        Self {
            kind,
            executable: false,
            children: Vec::new(),
            redirect: None,
            restricted: false,
        }
    }

    /// Adds the nodes of a syntax; its last node goes on at `redirect` and may end the line
    /// when `executable`.
    pub(super) fn add(&mut self, parts: &[Part], redirect: Option<Redirect>, executable: bool) {
        let Some((first, rest)) = parts.split_first() else {
            self.executable |= executable;
            self.redirect = redirect;
            return;
        };
        let kind = match first {
            Part::Literal(l) => NodeKind::Literal(l.clone()),
            Part::Arg { name, kind, asks } => NodeKind::Arg {
                name: name.clone(),
                kind: kind.clone(),
                asks: *asks,
            },
        };
        let at = self.children.iter().position(|c| c.kind == kind);
        let at = at.unwrap_or_else(|| {
            self.children.push(Self::new(kind));
            self.children.len() - 1
        });
        if let Some(child) = self.children.get_mut(at) {
            child.add(rest, redirect, executable);
        }
    }
}

/// The nodes of the root: one for each name and alias of each command.
#[must_use]
pub fn tree(specs: &[CommandSpec]) -> Vec<Node> {
    let mut out = Vec::new();
    for spec in specs {
        for name in std::iter::once(&spec.name).chain(&spec.aliases) {
            // The chain that the built-in `execute` takes, and a plugin's that takes it too.
            let chain = matches!(spec.syntaxes.as_slice(), [s] if matches!(
                s.as_slice(),
                [Part::Arg { name, kind: ArgKind::Text, .. }] if name == "chain"
            ));
            if spec.name == "execute" && chain {
                out.push(super::execute::tree(name));
                continue;
            }
            let mut node = Node::new(NodeKind::Literal(name.clone()));
            for syntax in &spec.syntaxes {
                node.add(syntax, None, true);
            }
            out.push(node);
        }
    }
    out
}

/// Flags the nodes of `nodes` that a sender of level 0 may not use: `open` is
/// the tree of that sender. A node that it only passes through, but that ends a
/// command for others, is flagged too, and with it what follows: the client has
/// one flag for a node, and it must ask for the command that needs the level
/// ([ADR-0439](../../../../../docs/adr/ADR-0439-the-client-asks-before-a-click-runs-an-operator-command.md)).
pub fn restrict(nodes: &mut [Node], open: &[Node]) {
    for node in nodes {
        let free = open.iter().find(|o| o.kind == node.kind);
        node.restricted = free.is_none_or(|o| node.executable && !o.executable);
        restrict(&mut node.children, free.map_or(&[], |o| &o.children));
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
    fn syntaxes_share_the_first_words_in_the_tree() {
        let roots = tree(&specs());
        assert_eq!(roots.len(), 2);
        assert_eq!(roots.first().map(|r| r.children.len()), Some(2));
    }

    fn spec(syntaxes: &[&str]) -> Vec<CommandSpec> {
        let mut out = specs();
        for s in &mut out {
            s.syntaxes = syntaxes
                .iter()
                .filter_map(|x| parse_syntax(x).ok())
                .collect();
        }
        out
    }

    #[test]
    fn what_level_0_may_not_use_is_restricted() {
        let mut all = tree(&spec(&["", "join <team:word>", "kick <who:player>"]));
        restrict(&mut all, &tree(&spec(&["join <team:word>"])));
        // `/arena` alone needs a level here, so the node that runs it does.
        for root in &all {
            assert!(root.restricted);
            let words: Vec<bool> = root.children.iter().map(|c| c.restricted).collect();
            assert_eq!(words, [false, true]);
        }
        let mut same = tree(&spec(&["join <team:word>"]));
        restrict(&mut same, &tree(&spec(&["join <team:word>"])));
        assert!(same.iter().all(|r| !r.restricted));
    }
}
