//! Hot reload in the kernel: what a reload set looks like to the tick loop,
//! and how the loop applies it between two ticks
//! ([ADR-0066](../../../../docs/adr/ADR-0066-rollback-and-the-reload-budget.md)).

mod apply;
mod migrate;
mod swap;

use std::any::Any;
use std::sync::Arc;
use std::sync::mpsc;

use orewyn_contracts::{Manifest, PluginId, Resolved};

use crate::kernel::slot::PluginSlot;

/// The new code of a plugin, as the host made it. The kernel only passes it on.
pub type Code = Arc<dyn Any + Send + Sync>;

/// A new instance that is made and has restored its state, but is not live yet.
pub type Prepared = Box<dyn Any + Send>;

/// One plugin of a reload set.
#[allow(
    clippy::large_enum_variant,
    reason = "one value for each plugin of a reload, built once"
)]
pub enum Change {
    /// Same ID and same worlds, new code or manifest.
    Replace {
        /// The new manifest.
        manifest: Arc<Manifest>,
        /// The new code.
        code: Code,
    },
    /// A plugin that was not running.
    Add(PluginSlot),
    /// A plugin whose worlds change: it starts again, with its saved state.
    Restart(PluginSlot),
    /// A plugin that is removed, with the state that it keeps for a later start.
    Remove(PluginId),
}

impl Change {
    /// The plugin that the change is about.
    #[must_use]
    pub fn id(&self) -> &PluginId {
        match self {
            Self::Replace { manifest, .. } => &manifest.id,
            Self::Add(slot) | Self::Restart(slot) => slot.id(),
            Self::Remove(id) => id,
        }
    }
}

/// A reload set, checked and built off the tick thread.
pub struct ReloadPlan {
    /// The graph that the set makes.
    pub graph: Resolved,
    /// The changes, in plugin-ID order.
    pub changes: Vec<Change>,
    /// The bands and rank list after the set.
    pub events: crate::kernel::EventSettings,
    /// What a replay needs to apply the same set: the files and the config.
    pub record: crate::kernel::replay::ReloadRecord,
    /// Runs once the set is live: registers contracts, removes those of removed plugins.
    pub commit: Box<dyn FnOnce() + Send>,
    /// Runs when the set is dropped: undoes what the host did early.
    pub rollback: Box<dyn FnOnce() + Send>,
}

/// What the kernel answers about a reload set.
pub type Outcome = Result<(), String>;

/// A reload set on its way to the kernel, with the place for the answer.
pub struct ReloadRequest {
    /// The set.
    pub plan: ReloadPlan,
    /// Where the kernel sends the outcome.
    pub reply: mpsc::Sender<Outcome>,
}

/// The sending side of the reload queue.
pub type ReloadSender = mpsc::Sender<ReloadRequest>;
/// The receiving side, which the kernel owns.
pub type ReloadReceiver = mpsc::Receiver<ReloadRequest>;
