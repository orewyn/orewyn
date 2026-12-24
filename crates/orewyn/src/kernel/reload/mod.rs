//! Hot reload in the kernel: what a reload set looks like to the tick loop,
//! and how the loop applies it between two ticks
//! ([ADR 0083](../../../docs/adr/0083-rollback-and-the-reload-budget.md)).

mod apply;
mod migrate;
mod rescope;
mod route;
mod swap;

use std::any::Any;
use std::sync::Arc;
use std::sync::mpsc;

use crate::plugin::{Manifest, PluginId, Resolved};

use crate::kernel::plugin::CopyFactory;
use crate::kernel::slot::PluginSlot;
use crate::kernel::world_plugin::WorldPlugin;

pub use route::{Owner, route};

/// The owner of a piece of plugin state: the instance, a world, or a section of a world.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StateKey {
    /// State of the whole instance.
    Instance,
    /// State of one world.
    World(String),
    /// State of one section (8 by 8 chunks) of a world.
    Section {
        /// The world.
        world: String,
        /// Section x.
        x: i32,
        /// Section z.
        z: i32,
    },
}

/// One entry that a plugin's save hook returned: its key and its own bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEntry {
    /// Who owns the state.
    pub key: StateKey,
    /// The plugin's serialisation. The host never reads it.
    pub bytes: Vec<u8>,
}

/// The new code of a plugin, as the host made it. The kernel only passes it on.
pub type Code = Arc<dyn Any + Send + Sync>;

/// A new copy that is made and has restored its state, but is not live yet.
pub type Prepared = Box<dyn Any + Send>;

/// One plugin of a reload set.
#[allow(
    clippy::large_enum_variant,
    reason = "one value for each plugin of a reload, built once"
)]
pub enum Change {
    /// Same ID and same scope, new code or manifest: every copy is replaced.
    Replace {
        /// The new manifest.
        manifest: Manifest,
        /// The new code.
        code: Code,
        /// Makes copies of a world or region plugin that start later.
        factory: Option<Box<dyn CopyFactory>>,
    },
    /// A plugin that was not running.
    Add {
        /// The plugin ID.
        id: PluginId,
        /// An instance-scope plugin, started.
        slot: Option<PluginSlot>,
        /// A world-scope plugin, whose copies start in the loaded worlds.
        world: Option<WorldPlugin>,
    },
    /// A plugin that changes scope or worlds: its copies go, new ones start,
    /// and the saved state is routed to the copy that owns each key.
    Rescope {
        /// The plugin ID.
        id: PluginId,
        /// The new instance-scope copy, started.
        slot: Option<PluginSlot>,
        /// The new world-scope plugin, whose copies start in the loaded worlds.
        world: Option<WorldPlugin>,
    },
    /// A plugin that is removed, with the state that it keeps for a later start.
    Remove(PluginId),
}

impl Change {
    /// The plugin that the change is about.
    #[must_use]
    pub fn id(&self) -> &PluginId {
        match self {
            Self::Replace { manifest, .. } => &manifest.id,
            Self::Add { id, .. } | Self::Rescope { id, .. } | Self::Remove(id) => id,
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
