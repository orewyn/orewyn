//! The `[events]` table of a manifest.

use std::collections::BTreeMap;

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
}

impl EventSub {
    /// Whether nothing happens that the plugin gave no valid answer about.
    #[must_use]
    pub const fn needs_answer(&self) -> bool {
        self.closed || self.hold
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
