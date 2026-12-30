//! What is added to what a client was sent about commands: completions, and
//! the commands of a proxy in the tree of an external instance.

use crate::model::command::{Node, NodeKind, Suggestions};
use crate::protocol::generated::play::clientbound::{CommandSuggestions, Commands};
use crate::protocol::generated::types::SuggestionEntry;
use crate::protocol::{BoundedString, PrefixedVec, VarInt, marker};

use super::{Numbered, setup};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The answer to the request `id` for completions.
pub(crate) fn suggestions_packet(
    id: i32,
    found: &Suggestions,
) -> Result<CommandSuggestions, EdgeError> {
    let number = |n: usize| VarInt(i32::try_from(n).unwrap_or(i32::MAX));
    let suggestions = found
        .items
        .iter()
        .map(|s| SuggestionEntry {
            text: BoundedString::truncated(s),
            tooltip: None,
        })
        .collect();
    Ok(CommandSuggestions {
        id: VarInt(id),
        start: number(found.start),
        length: number(found.length),
        suggestions: PrefixedVec::new(suggestions).map_err(|_| setup(&"too many completions"))?,
    })
}

pub(crate) async fn suggestions(
    io: &mut Io<marker::Play>,
    id: i32,
    found: &Suggestions,
) -> Result<(), EdgeError> {
    io.send(&suggestions_packet(id, found)?).await
}

/// Adds the commands `roots` to the tree that an instance sent, over its own
/// ones of the same name.
pub(crate) fn add(packet: &mut Commands, roots: &[Node]) -> Result<(), EdgeError> {
    let mut tree = Numbered {
        nodes: std::mem::take(&mut packet.nodes).into_vec(),
        ..Numbered::default()
    };
    let at = usize::try_from(packet.root_index.0).map_err(|e| setup(&e))?;
    let mut children = tree
        .nodes
        .get(at)
        .ok_or_else(|| setup(&"no root of the commands"))?
        .children
        .to_vec();
    children.retain(|child| {
        let node = usize::try_from(child.0)
            .ok()
            .and_then(|c| tree.nodes.get(c));
        let literal = node.and_then(|n| n.literal.as_ref());
        !roots.iter().any(|root| {
            matches!(&root.kind, NodeKind::Literal(l) if literal.is_some_and(|n| n.as_str() == l))
        })
    });
    for root in roots {
        children.push(tree.push(root)?);
    }
    if let Some(root) = tree.nodes.get_mut(at) {
        root.children = PrefixedVec::new(children).map_err(|_| setup(&"too many commands"))?;
    }
    packet.nodes = PrefixedVec::new(tree.nodes).map_err(|_| setup(&"too many commands"))?;
    Ok(())
}
