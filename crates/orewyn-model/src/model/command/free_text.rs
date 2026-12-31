//! Which words of a command line a sender chose freely: the one table that a required check
//! goes by while it gives no answer
//! ([ADR-3525](../../../../../docs/adr/ADR-3525-commands-without-free-text-need-no-answer.md)).

use super::{ArgKind, CommandSpec, Invocation, Part};

/// A selector with no options, a UUID or the name of an account: what names a player or an
/// entity and can say little else. Options, such as `@a[name=...]`, hold any text.
fn names_someone(word: &str) -> bool {
    let selector = |s: &str| s.len() == 1 && "pnraes".contains(s);
    let account = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    word.strip_prefix('@').map_or_else(
        || (word.len() <= 16 && word.bytes().all(account)) || uuid::Uuid::try_parse(word).is_ok(),
        selector,
    )
}

impl ArgKind {
    /// Whether `word`, which fits the kind, can say what the sender likes. A kind that the
    /// matcher takes any word for does, whatever the command then makes of the word.
    fn takes_text(&self, word: &str) -> bool {
        // No `_` arm: a new kind does not compile until it has a row here.
        match self {
            Self::Choice(_)
            | Self::Int { .. }
            | Self::Decimal { .. }
            | Self::Duration
            | Self::Bool
            | Self::IntRange
            | Self::FloatRange
            | Self::Uuid
            | Self::Angle
            | Self::Rotation
            | Self::Position
            | Self::BlockPos
            | Self::Vec2
            | Self::ColumnPos => false,
            Self::Player | Self::Players | Self::Entity | Self::Entities | Self::OfflinePlayer => {
                !names_someone(word)
            }
            Self::Word
            | Self::Text
            | Self::Block
            | Self::BlockPredicate
            | Self::Structure
            | Self::Biome
            | Self::Poi
            | Self::Item
            | Self::World
            | Self::Swizzle
            | Self::Id
            | Self::Resource(_)
            | Self::ResourceOrTag(_)
            | Self::Quoted
            | Self::Component
            | Self::Nbt
            | Self::NbtTag
            | Self::NbtPath
            | Self::ItemPredicate
            | Self::Slot
            | Self::Slots
            | Self::Particle
            | Self::Message
            | Self::ScoreHolder
            | Self::ScoreHolders => true,
        }
    }
}

/// Whether the line that matched `spec` as `i` holds words that its sender chose freely.
#[must_use]
pub fn has_free_text(spec: &CommandSpec, i: &Invocation) -> bool {
    let parts = spec.syntaxes.get(i.syntax);
    parts.is_none_or(|parts| {
        parts.iter().any(|p| match p {
            Part::Arg { name, kind, .. } => kind.takes_text(i.arg(name)),
            Part::Literal(_) => false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::command::{matches, parse_syntax};

    fn free(syntax: &str, line: &str) -> bool {
        let spec = CommandSpec {
            name: "c".into(),
            aliases: Vec::new(),
            level: 0,
            description: String::new(),
            syntaxes: vec![parse_syntax(syntax).unwrap()],
        };
        has_free_text(&spec, &matches(&spec, line).unwrap())
    }

    #[test]
    fn choices_numbers_places_flags_and_players_are_no_free_text() {
        assert!(!free("", ""));
        assert!(!free(
            "set <mode:on|off> <n:int> <flag:bool>",
            "set on 4 true"
        ));
        assert!(!free("<at:position> <turn:rotation>", "~ 64 ~1 0 90"));
        assert!(!free("<at:block_pos> <for:duration>", "1 2 3 10s"));
        assert!(!free("<who:player> <to:entities>", "Ann_1 @e"));
        assert!(!free(
            "<who:offline_player>",
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        ));
    }

    #[test]
    fn a_word_that_the_sender_likes_is_free_text() {
        assert!(free("<reason:text>", "you are bad"));
        assert!(free("<what:message>", "hi"));
        assert!(free("<name:word>", "hi"));
        assert!(free("<item:item>", "hi"));
        assert!(free("<axes:swizzle>", "hi"));
        assert!(free("<holder:score_holder>", "hi"));
        // As a player's name, these can name nobody.
        assert!(free("<who:player>", "you-are-bad"));
        assert!(free("<who:player>", "a_name_that_is_too_long"));
        assert!(free("<who:players>", "@a[name=!\"you are bad\"]"));
    }
}
