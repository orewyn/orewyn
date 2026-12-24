//! The shape of a parsed table: pools of entries.

use crate::vanilla::loot::condition::Condition;
use crate::vanilla::loot::function::Function;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::number::{Float, Int};

#[derive(Clone, Debug)]
pub(crate) enum Kind {
    Item(Id),
    Empty,
    /// The items of a tag: one entry each when `expand`, else all at once.
    Tag(Vec<Id>, bool),
    /// Another table, by its position in [`crate::vanilla::loot::LootTables`].
    Table(usize),
    Inline(Box<LootTable>),
    Dynamic(Id),
}

/// An entry that can be chosen.
#[derive(Clone, Debug)]
pub(crate) struct Leaf {
    pub(crate) weight: i32,
    pub(crate) quality: i32,
    /// The entry's functions, then those of the composites around it.
    pub(crate) functions: Vec<Function>,
    pub(crate) kind: Kind,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Composite {
    Alternatives,
    Group,
    Sequence,
}

#[derive(Clone, Debug)]
pub(crate) enum Node {
    Leaf(Leaf),
    Composite(Composite, Vec<Entry>),
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) condition: Option<Condition>,
    pub(crate) node: Node,
}

#[derive(Clone, Debug)]
pub(crate) struct Pool {
    pub(crate) condition: Option<Condition>,
    pub(crate) functions: Vec<Function>,
    pub(crate) rolls: Int,
    pub(crate) bonus_rolls: Float,
    pub(crate) entries: Vec<Entry>,
}

/// One parsed loot table.
#[derive(Clone, Debug)]
pub struct LootTable {
    pub(crate) id: Id,
    pub(crate) random_sequence: Option<Id>,
    pub(crate) functions: Vec<Function>,
    pub(crate) pools: Vec<Pool>,
}

impl LootTable {
    /// A table with nothing in it.
    pub(crate) fn empty(id: Id) -> Self {
        Self {
            id,
            random_sequence: None,
            functions: Vec::new(),
            pools: Vec::new(),
        }
    }

    /// The table's ID, such as `minecraft:chests/simple_dungeon`.
    #[must_use]
    pub fn id(&self) -> &Id {
        &self.id
    }

    /// The named random sequence that rolls without a seed use.
    #[must_use]
    pub fn random_sequence(&self) -> Option<&Id> {
        self.random_sequence.as_ref()
    }
}
