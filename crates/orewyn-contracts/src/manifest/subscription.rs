//! The `[events]` table of a manifest.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::plugin::events::{DecisionKind, EventDef, MergeRule, RawEvent};

mod typed_text;

pub use typed_text::{CodeSubscription, subscribe};

/// An event subscription.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSub {
    /// The fields that the plugin sets. A shorthand for `decide.<field> = ["set"]`.
    #[serde(default)]
    pub sets: Vec<String>,
    /// The kinds of decision that the plugin may return, for each field.
    #[serde(default)]
    pub decide: BTreeMap<String, Vec<DecisionKind>>,
    /// Whether the plugin reacts to the result of the event.
    #[serde(default)]
    pub react: bool,
    /// For `orewyn:player/chat` only: lines wait while the plugin does not
    /// answer, and the plugin is not paused for its traps.
    #[serde(default)]
    pub hold: bool,
    /// Whether the event needs the plugin's answer: what it gave no valid answer
    /// about is cancelled, and nothing turns the plugin off while the instance
    /// runs.
    #[serde(default)]
    pub closed: bool,
    /// For `orewyn:player/use-item-on-block` only: the items that the plugin hears of.
    /// `None` is every item.
    #[serde(default)]
    pub items: Option<BTreeSet<String>>,
    /// For `orewyn:player/use-item-on-block` only: the blocks that the plugin hears of.
    /// `None` is every block.
    #[serde(default)]
    pub blocks: Option<BTreeSet<String>>,
    /// For `orewyn:instance/tick` only: when the plugin hears it. `None` is every tick.
    #[serde(default)]
    pub when: Option<When>,
}

/// When a subscription to the tick hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// While a player is online, and in a tick in which the plugin is called for something
    /// else.
    PlayersOnline,
}

impl EventSub {
    /// Whether nothing happens that the plugin gave no valid answer about.
    #[must_use]
    pub const fn needs_answer(&self) -> bool {
        self.closed || self.hold
    }

    /// Whether the plugin hears of the event when it is about `item` used on `block`.
    #[must_use]
    pub fn hears_use(&self, item: &str, block: &str) -> bool {
        let names =
            |set: &Option<BTreeSet<String>>, id| set.as_ref().is_none_or(|s| s.contains(id));
        names(&self.items, item) && names(&self.blocks, block)
    }

    /// Whether some event reaches both this plugin and `other`: they share an item and
    /// a block.
    #[must_use]
    pub fn shares_uses(&self, other: &Self) -> bool {
        let meet = |mine: &Option<BTreeSet<String>>, theirs: &Option<BTreeSet<String>>| match (
            mine, theirs,
        ) {
            (Some(mine), Some(theirs)) => !mine.is_disjoint(theirs),
            _ => true,
        };
        meet(&self.items, &other.items) && meet(&self.blocks, &other.blocks)
    }

    /// Each field with the kinds that the plugin declared for it, sorted.
    /// `sets` stands for the one kind that the field's merge rule uses to
    /// supply a value: Set, Add, Transform or Cancel.
    #[must_use]
    pub fn declared(&self, def: &EventDef) -> BTreeMap<String, Vec<DecisionKind>> {
        let mut out: BTreeMap<String, Vec<DecisionKind>> = BTreeMap::new();
        for f in &self.sets {
            let kind = def.field(f).map_or(DecisionKind::Set, |fd| match fd.rule {
                MergeRule::Veto => DecisionKind::Cancel,
                MergeRule::Value => DecisionKind::Set,
                MergeRule::SetOps => DecisionKind::Add,
                MergeRule::Pipeline => DecisionKind::Transform,
            });
            out.entry(f.clone()).or_default().push(kind);
        }
        for (f, kinds) in &self.decide {
            out.entry(f.clone()).or_default().extend(kinds);
        }
        for kinds in out.values_mut() {
            kinds.sort();
            kinds.dedup();
        }
        out
    }
}

#[derive(Deserialize, Default)]
pub(super) struct RawEvents {
    #[serde(default)]
    pub(super) defines: BTreeMap<String, RawEvent>,
    #[serde(flatten)]
    pub(super) subs: BTreeMap<String, EventSub>,
}
