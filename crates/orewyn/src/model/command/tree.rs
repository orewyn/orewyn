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
            if spec.name == "execute" {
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
}
