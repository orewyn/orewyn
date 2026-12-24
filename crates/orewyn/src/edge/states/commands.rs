//! The command tree and the completions as packets.

use crate::model::command::{ArgKind, Node, NodeKind, Suggestions};
use crate::protocol::generated::play::clientbound::{CommandSuggestions, Commands};
use crate::protocol::generated::types::{
    ArgumentParser, CommandArgument, CommandNode, EntityArgumentOptions, IntBounds,
    SuggestionEntry, SuggestionProvider,
};
use crate::protocol::{BoundedString, Identifier, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

fn setup(e: &impl ToString) -> EdgeError {
    EdgeError::Setup(e.to_string())
}

/// An entry of a registry, or a tag of it.
fn tagged(registry: &str) -> ArgumentParser {
    Identifier::minecraft(registry).map_or(ArgumentParser::Word, |registry| {
        ArgumentParser::ResourceOrTag { registry }
    })
}

/// The parser of an argument, and the completions the client cannot make
/// itself.
fn parser(kind: &ArgKind) -> (ArgumentParser, Option<SuggestionProvider>) {
    let players = |single| ArgumentParser::Entity {
        options: EntityArgumentOptions {
            single,
            players_only: true,
        },
    };
    let plain = |p| (p, None);
    match kind {
        ArgKind::Word => plain(ArgumentParser::Word),
        ArgKind::Text => plain(ArgumentParser::GreedyString),
        ArgKind::Bool => plain(ArgumentParser::Bool),
        ArgKind::Int { min, max } => plain(ArgumentParser::Integer {
            bounds: IntBounds {
                min: (*min != i32::MIN).then_some(*min),
                max: (*max != i32::MAX).then_some(*max),
            },
        }),
        ArgKind::Player => plain(players(true)),
        ArgKind::Players => plain(players(false)),
        ArgKind::Position => plain(ArgumentParser::Vec3 {
            center_correct: true,
        }),
        ArgKind::BlockPos => plain(ArgumentParser::BlockPos),
        ArgKind::Block => plain(ArgumentParser::BlockState),
        ArgKind::BlockPredicate => plain(ArgumentParser::BlockPredicate),
        ArgKind::Structure => plain(tagged("worldgen/structure")),
        ArgKind::Biome => plain(tagged("worldgen/biome")),
        ArgKind::Poi => plain(tagged("point_of_interest_type")),
        ArgKind::Choice(c) => {
            let values = c.iter().map(|v| BoundedString::truncated(v)).collect();
            let provider = PrefixedVec::new(values)
                .ok()
                .map(|values| SuggestionProvider::Literal { values });
            (ArgumentParser::Word, provider)
        }
    }
}

/// Appends a node and the nodes under it, and returns its index.
fn push(nodes: &mut Vec<CommandNode>, node: &Node) -> Result<VarInt, EdgeError> {
    let at = nodes.len();
    let (literal, argument, suggestions) = match &node.kind {
        NodeKind::Literal(l) => (Some(BoundedString::truncated(l)), None, None),
        NodeKind::Arg { name, kind } => {
            let (parser, suggestions) = parser(kind);
            let argument = CommandArgument {
                name: BoundedString::truncated(name),
                parser,
            };
            (None, Some(argument), suggestions)
        }
    };
    nodes.push(CommandNode {
        executable: node.executable,
        restricted: false,
        children: PrefixedVec::empty(),
        redirect: None,
        literal,
        argument,
        suggestions,
    });
    set_children(nodes, at, &node.children)?;
    Ok(VarInt(i32::try_from(at).map_err(|e| setup(&e))?))
}

fn set_children(
    nodes: &mut Vec<CommandNode>,
    at: usize,
    children: &[Node],
) -> Result<(), EdgeError> {
    let indexes = children
        .iter()
        .map(|c| push(nodes, c))
        .collect::<Result<Vec<_>, _>>()?;
    let list = PrefixedVec::new(indexes).map_err(|_| setup(&"too many commands"))?;
    if let Some(n) = nodes.get_mut(at) {
        n.children = list;
    }
    Ok(())
}

pub(crate) async fn tree(io: &mut Io<marker::Play>, roots: &[Node]) -> Result<(), EdgeError> {
    let mut nodes = vec![CommandNode {
        executable: false,
        restricted: false,
        children: PrefixedVec::empty(),
        redirect: None,
        literal: None,
        argument: None,
        suggestions: None,
    }];
    set_children(&mut nodes, 0, roots)?;
    io.send(&Commands {
        nodes: PrefixedVec::new(nodes).map_err(|_| setup(&"too many commands"))?,
        root_index: VarInt(0),
    })
    .await
}

pub(crate) async fn suggestions(
    io: &mut Io<marker::Play>,
    id: i32,
    found: &Suggestions,
) -> Result<(), EdgeError> {
    let number = |n: usize| VarInt(i32::try_from(n).unwrap_or(i32::MAX));
    let suggestions = found
        .items
        .iter()
        .map(|s| SuggestionEntry {
            text: BoundedString::truncated(s),
            tooltip: None,
        })
        .collect();
    io.send(&CommandSuggestions {
        id: VarInt(id),
        start: number(found.start),
        length: number(found.length),
        suggestions: PrefixedVec::new(suggestions).map_err(|_| setup(&"too many completions"))?,
    })
    .await
}
