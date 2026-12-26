//! The hooks of a region copy, which [`crate::kernel::plugin::PluginInstance::hook`] takes.

use crate::model::{RegionKey, Section};

/// A region hook ([ADR 0069](../../docs/adr/0069-merge-and-split-hooks.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hook<'a> {
    /// The copy is merged into another: return its state.
    MergeOut,
    /// Another copy was merged into this one.
    MergeIn {
        /// The region that merged away.
        from: RegionKey,
        /// What its `merge-out` returned.
        state: &'a [u8],
    },
    /// The region splits: return what the new region needs.
    SplitOut {
        /// The new region.
        into: RegionKey,
        /// The sections that go to it.
        sections: &'a [Section],
    },
    /// This copy is the new region of a split.
    SplitIn {
        /// The region that was split.
        from: RegionKey,
        /// What its `split-out` returned.
        state: &'a [u8],
    },
}
