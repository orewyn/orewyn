//! Entity selectors, `@a[distance=..5]`: what was written. The kernel finds the entities.

mod parse;
mod range;
mod readable;

pub use parse::parse;
pub use range::Range;
pub use readable::{KnownType, readable};

/// Which of `@p`, `@n`, `@r`, `@a`, `@e` and `@s` was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The nearest player.
    Nearest,
    /// The nearest entity.
    NearestEntity,
    /// A random player.
    Random,
    /// Every player.
    Players,
    /// Every entity.
    Entities,
    /// What runs the command.
    Executor,
}

/// The order in which the entities are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// In the order in which they appeared.
    Arbitrary,
    /// The nearest first.
    Nearest,
    /// The furthest first.
    Furthest,
    /// Shuffled.
    Random,
}

/// A condition that an entity must meet.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    /// `name=`: the whole name.
    Name(String),
    /// `type=`: an entity type ID, or a tag written with `#`.
    Type(String),
    /// `gamemode=`: only players have one.
    GameMode(String),
    /// `level=`: only players have one.
    Level(Range),
    /// `x_rotation=`: the pitch.
    Pitch(Range),
    /// `y_rotation=`: the yaw.
    Yaw(Range),
    /// `tag=`: an empty one holds for an entity without tags.
    Tag(String),
    /// `scores=`: a score of each objective in its range.
    Scores(Vec<(String, Range)>),
    /// `team=`: orewyn gives no entity one yet, so this holds only for none.
    Untagged(String),
}

/// One condition, as written or with `!`.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Whether it was written with `!`.
    pub not: bool,
    /// What it asks.
    pub filter: Filter,
}

/// A selector.
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    /// What was written after `@`.
    pub base: Base,
    /// At most so many.
    pub limit: Option<usize>,
    /// The order.
    pub sort: Sort,
    /// `x`, `y`, `z`: each replaces one coordinate of where distances count from.
    pub origin: [Option<f64>; 3],
    /// `dx`, `dy`, `dz`: the size of a box, when one of them is written.
    pub delta: [Option<f64>; 3],
    /// `distance=`.
    pub distance: Option<Range>,
    /// The other conditions; all must hold.
    pub checks: Vec<Check>,
}

impl Selector {
    /// Whether it can find an entity that is no player.
    #[must_use]
    pub fn includes_entities(&self) -> bool {
        let players_only = self
            .checks
            .iter()
            .any(|c| !c.not && c.filter == Filter::Type("minecraft:player".to_owned()));
        matches!(
            self.base,
            Base::Entities | Base::Executor | Base::NearestEntity
        ) && !players_only
    }

    /// Whether it can find more than one.
    #[must_use]
    pub fn many(&self) -> bool {
        self.base != Base::Executor && self.limit != Some(1)
    }

    /// Whether only entities of the source's world can match, as vanilla does once a
    /// selector asks for a place.
    #[must_use]
    pub fn in_one_world(&self) -> bool {
        self.distance.is_some() || self.origin.iter().chain(&self.delta).any(Option::is_some)
    }
}
