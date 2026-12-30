//! Every advancement, indexed once and shared by all players.

mod build;
mod display;
mod files;
mod index;
mod layout;
mod parse;
mod source;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub use display::{Display, Frame, Rewards};
pub use files::Files;
pub use source::Source;

use crate::vanilla::progress::predicate::Pred;
use crate::vanilla::progress::{Id, Trigger};

/// The position of an advancement in a [`Catalogue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AdvIdx(pub(crate) u32);

/// The position of a criterion in a [`Catalogue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CritIdx(pub(crate) u32);

impl AdvIdx {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

impl CritIdx {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// One criterion of an advancement.
#[derive(Debug)]
pub struct Criterion {
    /// The advancement it belongs to.
    pub advancement: AdvIdx,
    /// Its name, unique within the advancement.
    pub name: Box<str>,
    /// What can complete it.
    pub trigger: Trigger,
    /// What must hold for the trigger's event.
    pub conditions: Pred,
}

/// One advancement.
#[derive(Debug)]
pub struct Advancement {
    /// Its identifier.
    pub id: Id,
    /// The advancement above it in the tree.
    pub parent: Option<AdvIdx>,
    /// The advancements below it, in identifier order.
    pub children: Vec<AdvIdx>,
    /// The top of its tree.
    pub root: AdvIdx,
    /// Groups of criteria; each group needs one.
    pub requirements: Vec<Vec<CritIdx>>,
    /// What completing it gives.
    pub rewards: Rewards,
    /// How clients show it; `None` for hidden bookkeeping such as recipes.
    pub display: Option<Display>,
    /// Where the client draws it in its tab.
    pub position: (f32, f32),
    pub(crate) criteria: Range<u32>,
}

impl Advancement {
    /// Its criteria.
    pub fn criteria(&self) -> impl Iterator<Item = CritIdx> + use<> {
        self.criteria.clone().map(CritIdx)
    }
}

/// The immutable set of advancements.
#[derive(Debug, Default)]
pub struct Catalogue {
    advancements: Vec<Advancement>,
    criteria: Vec<Criterion>,
    by_id: BTreeMap<Id, AdvIdx>,
    index: Vec<index::Bucket>,
    unsupported: BTreeSet<String>,
    /// Per advancement: whether anything in its tree has a display.
    shown: Vec<bool>,
}

impl Catalogue {
    /// The advancement with this identifier.
    #[must_use]
    pub fn find(&self, id: &Id) -> Option<AdvIdx> {
        self.by_id.get(id).copied()
    }

    /// All advancements in identifier order.
    pub fn indices(&self) -> impl Iterator<Item = AdvIdx> + use<> {
        (0..self.advancements.len()).filter_map(|i| u32::try_from(i).ok().map(AdvIdx))
    }

    /// The advancement at an index of this catalogue.
    #[must_use]
    pub fn advancement(&self, i: AdvIdx) -> Option<&Advancement> {
        self.advancements.get(i.index())
    }

    /// The criterion at an index of this catalogue.
    #[must_use]
    pub fn criterion(&self, i: CritIdx) -> Option<&Criterion> {
        self.criteria.get(i.index())
    }

    /// The criterion of an advancement by name.
    #[must_use]
    pub fn criterion_named(&self, i: AdvIdx, name: &str) -> Option<CritIdx> {
        self.advancement(i)?
            .criteria()
            .find(|&c| self.criterion(c).is_some_and(|c| c.name.as_ref() == name))
    }

    /// The number of advancements.
    #[must_use]
    pub fn len(&self) -> usize {
        self.advancements.len()
    }

    /// Whether there are no advancements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.advancements.is_empty()
    }

    /// The number of criteria over all advancements.
    #[must_use]
    pub fn criteria_len(&self) -> usize {
        self.criteria.len()
    }

    /// Every part of a condition that cannot be checked, as `trigger: part`.
    #[must_use]
    pub fn unsupported(&self) -> &BTreeSet<String> {
        &self.unsupported
    }

    /// The criteria an event with this subject could complete.
    pub(crate) fn candidates(&self, t: Trigger, subject: Option<&Id>) -> index::Candidates<'_> {
        self.index
            .get(t as usize)
            .map_or_else(index::Candidates::default, |b| b.candidates(subject))
    }

    pub(crate) fn tree_is_shown(&self, root: AdvIdx) -> bool {
        self.shown.get(root.index()) == Some(&true)
    }
}
