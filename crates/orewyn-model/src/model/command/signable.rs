//! The argument of a line that a client signs: its `minecraft:message`
//! ([ADR-2623](../../../../../docs/adr/ADR-2623-command-messages-are-signed.md)).

use super::{ArgKind, Node, NodeKind, Part, Redirect, matching};

/// How many steps of the tree a line is tried against, so that no line takes
/// long: far more than an `execute` chain that a player types.
const STEPS: usize = 4096;
/// How many bytes of a line its arguments are read from, in all: reading one
/// takes what is left of the line.
const BYTES: usize = 1 << 20;

/// The name and the text of the message argument of `line`, if the tree of the
/// sender, `roots`, has one for it. A message takes the rest of its line, so
/// there is at most one.
#[must_use]
pub fn message_argument<'t, 'l>(roots: &'t [Node], line: &'l str) -> Option<(&'t str, &'l str)> {
    // The nodes that may follow, those of the `execute` passed, and what is left.
    let mut open = vec![(roots, roots, line)];
    let mut left = BYTES;
    for _ in 0..STEPS {
        let (nodes, execute, rest) = open.pop()?;
        let rest = rest.trim_start_matches(' ');
        let Some(word) = rest.split(' ').next().filter(|w| !w.is_empty()) else {
            continue;
        };
        // Pushed last to first, so that the first node is tried first.
        for node in nodes.iter().rev() {
            let used = match &node.kind {
                NodeKind::Literal(literal) => (literal == word).then_some(word.len()),
                NodeKind::Arg { name, kind, .. } if *kind == ArgKind::Message => {
                    return Some((name, rest));
                }
                NodeKind::Arg { name, kind, asks } => {
                    let part = Part::Arg {
                        name: name.clone(),
                        kind: kind.clone(),
                        asks: *asks,
                    };
                    left = left.checked_sub(rest.len())?;
                    matching::prefix(&vec![part], rest).map(|(_, used)| used)
                }
            };
            let Some(used) = used else {
                continue;
            };
            let after = rest.get(used..).unwrap_or_default();
            let execute = if std::ptr::eq(nodes, roots) {
                node.children.as_slice()
            } else {
                execute
            };
            let next = match node.redirect {
                Some(Redirect::Root) => roots,
                Some(Redirect::Execute) => execute,
                None => node.children.as_slice(),
            };
            open.push((next, execute, after));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::command::{CommandSpec, parse_syntax, tree};

    fn spec(name: &str, syntax: &str) -> CommandSpec {
        CommandSpec {
            name: name.into(),
            aliases: Vec::new(),
            level: 0,
            description: String::new(),
            syntaxes: vec![parse_syntax(syntax).unwrap_or_default()],
        }
    }

    #[test]
    fn the_message_of_a_line_is_found_behind_its_arguments_and_redirects() {
        let roots = tree(&[
            spec("msg", "<target:players> <message:message>"),
            spec("say", "<message:message>"),
            spec("note", "<text:text>"),
            spec("execute", "<chain:text>"),
        ]);
        let found = |line| message_argument(&roots, line);
        assert_eq!(found("msg Bob hi  there"), Some(("message", "hi  there")));
        assert_eq!(
            found("execute as @a at @s run say hi"),
            Some(("message", "hi"))
        );
        // A line that costs too much to read is left unsigned.
        let long = format!("execute {}run say hi", "at @s ".repeat(3000));
        assert_eq!(found(&long), None);
        assert_eq!(found("note hi"), None);
        assert_eq!(found("msg Bob"), None);
        assert_eq!(found("nothing hi"), None);
    }
}
