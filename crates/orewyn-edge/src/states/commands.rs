//! The command tree and the completions as packets.

use crate::model::command::{ArgKind, Node, NodeKind, Redirect, Suggestions};
use crate::protocol::generated::play::clientbound::{CommandSuggestions, Commands};
use crate::protocol::generated::types::{
    ArgumentParser, CommandArgument, CommandNode, DoubleBounds, EntityArgumentOptions, IntBounds,
    SuggestionEntry, SuggestionProvider,
};
use crate::protocol::{BoundedString, Identifier, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::setup;

/// An entry of a registry, or a tag of it.
fn tagged(registry: &str) -> ArgumentParser {
    Identifier::minecraft(registry).map_or(ArgumentParser::Word, |registry| {
        ArgumentParser::ResourceOrTag { registry }
    })
}

/// An entry of a registry.
fn entry(registry: &str) -> ArgumentParser {
    Identifier::minecraft(registry).map_or(ArgumentParser::Word, |registry| {
        ArgumentParser::Resource { registry }
    })
}

/// Vanilla's score holder, whose names the client does not complete by itself.
fn score_holder(kind: &ArgKind) -> (ArgumentParser, Option<SuggestionProvider>) {
    let multiple = *kind == ArgKind::ScoreHolders;
    let parser = ArgumentParser::ScoreHolder { multiple };
    (parser, Some(SuggestionProvider::AskServer))
}

/// The parser of an argument, and the completions the client cannot make
/// itself.
fn parser(kind: &ArgKind) -> (ArgumentParser, Option<SuggestionProvider>) {
    let entities = |single, players_only| ArgumentParser::Entity {
        options: EntityArgumentOptions {
            single,
            players_only,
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
        ArgKind::Player => plain(entities(true, true)),
        ArgKind::Players => plain(entities(false, true)),
        ArgKind::Entity => plain(entities(true, false)),
        ArgKind::Entities => plain(entities(false, false)),
        ArgKind::Rotation => plain(ArgumentParser::Rotation),
        ArgKind::Position => plain(ArgumentParser::Vec3 {
            center_correct: true,
        }),
        ArgKind::BlockPos => plain(ArgumentParser::BlockPos),
        ArgKind::Block => plain(ArgumentParser::BlockState),
        ArgKind::BlockPredicate => plain(ArgumentParser::BlockPredicate),
        ArgKind::Structure => plain(tagged("worldgen/structure")),
        ArgKind::Biome => plain(tagged("worldgen/biome")),
        ArgKind::Poi => plain(tagged("point_of_interest_type")),
        ArgKind::Decimal { min, max } => plain(ArgumentParser::Double {
            bounds: DoubleBounds {
                min: (*min > f64::MIN).then_some(*min),
                max: (*max < f64::MAX).then_some(*max),
            },
        }),
        ArgKind::Duration => plain(ArgumentParser::Time {
            bounds: IntBounds {
                min: Some(0),
                max: None,
            },
        }),
        ArgKind::Item => plain(ArgumentParser::ItemStack),
        // The client knows the dimensions, not the worlds that plugins make.
        ArgKind::World => (
            ArgumentParser::Dimension,
            Some(SuggestionProvider::AskServer),
        ),
        ArgKind::OfflinePlayer => plain(ArgumentParser::GameProfile),
        ArgKind::Angle => plain(ArgumentParser::Angle),
        ArgKind::Vec2 => plain(ArgumentParser::Vec2 {
            center_correct: true,
        }),
        ArgKind::ColumnPos => plain(ArgumentParser::ColumnPos),
        ArgKind::Swizzle => plain(ArgumentParser::Swizzle),
        ArgKind::IntRange => plain(ArgumentParser::IntRange),
        ArgKind::FloatRange => plain(ArgumentParser::FloatRange),
        ArgKind::Id => plain(ArgumentParser::ResourceLocation),
        ArgKind::Resource(r) => plain(entry(r)),
        ArgKind::ResourceOrTag(r) => plain(tagged(r)),
        ArgKind::Uuid => plain(ArgumentParser::Uuid),
        ArgKind::Quoted => plain(ArgumentParser::QuotedString),
        ArgKind::Component => plain(ArgumentParser::Component),
        ArgKind::Nbt => plain(ArgumentParser::NbtCompoundTag),
        ArgKind::NbtTag => plain(ArgumentParser::NbtTag),
        ArgKind::NbtPath => plain(ArgumentParser::NbtPath),
        ArgKind::ItemPredicate => plain(ArgumentParser::ItemPredicate),
        ArgKind::Slot => plain(ArgumentParser::ItemSlot),
        ArgKind::Slots => plain(ArgumentParser::ItemSlots),
        ArgKind::Particle => plain(ArgumentParser::Particle),
        ArgKind::Message => plain(ArgumentParser::Message),
        ArgKind::ScoreHolder | ArgKind::ScoreHolders => score_holder(kind),
        ArgKind::Choice(c) => {
            let values = c.iter().map(|v| BoundedString::truncated(v)).collect();
            let provider = PrefixedVec::new(values)
                .ok()
                .map(|values| SuggestionProvider::Literal { values });
            (ArgumentParser::Word, provider)
        }
    }
}

/// The nodes of the tree as the packet numbers them.
#[derive(Default)]
struct Numbered {
    nodes: Vec<CommandNode>,
    /// The node that the steps of `execute` hang under.
    execute: Option<VarInt>,
    /// The nodes that go on elsewhere, which are pointed there once all are numbered.
    redirects: Vec<(usize, Redirect)>,
}

impl Numbered {
    /// Appends a node and the nodes under it, and returns its index.
    fn push(&mut self, node: &Node) -> Result<VarInt, EdgeError> {
        let at = self.nodes.len();
        let index = VarInt(i32::try_from(at).map_err(|e| setup(&e))?);
        let (literal, argument, suggestions) = match &node.kind {
            NodeKind::Literal(l) => (Some(BoundedString::truncated(l)), None, None),
            NodeKind::Arg { name, kind, asks } => {
                let (parser, mut suggestions) = parser(kind);
                if *asks {
                    suggestions = Some(SuggestionProvider::AskServer);
                }
                let argument = CommandArgument {
                    name: BoundedString::truncated(name),
                    parser,
                };
                (None, Some(argument), suggestions)
            }
        };
        self.nodes.push(CommandNode {
            executable: node.executable,
            restricted: node.restricted,
            children: PrefixedVec::empty(),
            redirect: None,
            literal,
            argument,
            suggestions,
        });
        if node.kind == NodeKind::Literal("execute".to_owned()) {
            self.execute.get_or_insert(index);
        }
        if let Some(to) = node.redirect {
            self.redirects.push((at, to));
        }
        self.set_children(at, &node.children)?;
        Ok(index)
    }

    fn set_children(&mut self, at: usize, children: &[Node]) -> Result<(), EdgeError> {
        let indexes = children
            .iter()
            .map(|c| self.push(c))
            .collect::<Result<Vec<_>, _>>()?;
        let list = PrefixedVec::new(indexes).map_err(|_| setup(&"too many commands"))?;
        if let Some(n) = self.nodes.get_mut(at) {
            n.children = list;
        }
        Ok(())
    }

    fn point_redirects(&mut self) {
        for (at, to) in &self.redirects {
            let target = match to {
                Redirect::Root => Some(VarInt(0)),
                Redirect::Execute => self.execute,
            };
            if let Some(n) = self.nodes.get_mut(*at) {
                n.redirect = target;
            }
        }
    }
}

pub(crate) async fn tree(io: &mut Io<marker::Play>, roots: &[Node]) -> Result<(), EdgeError> {
    let mut tree = Numbered {
        nodes: vec![CommandNode {
            executable: false,
            restricted: false,
            children: PrefixedVec::empty(),
            redirect: None,
            literal: None,
            argument: None,
            suggestions: None,
        }],
        ..Numbered::default()
    };
    tree.set_children(0, roots)?;
    tree.point_redirects();
    io.send(&Commands {
        nodes: PrefixedVec::new(tree.nodes).map_err(|_| setup(&"too many commands"))?,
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
