//! What the kernel gives a plugin and what it takes back. A WebAssembly
//! plugin (in `loam-host`) and a native foundation both implement
//! [`PluginInstance`], so the kernel never knows which it runs.

use crate::events::wire::{ApplyRequest, Batch, BatchDecisions, Reaction, Verdict};
use loam_contracts::Handle;
use loam_model::{RegionKey, Section};
use loam_plugin::Scope;

/// The rows of one query, as packed for one plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryInput {
    /// The query name from the manifest.
    pub name: String,
    /// The number of rows.
    pub rows: u32,
    /// One handle for each row, eight bytes each; `None` when unchanged since the last call.
    pub handles: Option<Vec<u8>>,
    /// The columns, in the order of the manifest's `read` list.
    pub columns: Vec<ColumnInput>,
}

/// One column: the rows of one component, one after another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInput {
    /// The component ID.
    pub component: String,
    /// The bytes; `None` when unchanged since the last call. The plugin keeps its copy.
    pub data: Option<Vec<u8>>,
}

/// A world event for a plugin, as the plugin reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldEvent {
    /// `loam:world/player-entered` or `loam:world/player-left`.
    pub event: &'static str,
    /// The player's handle. It is stale after a disconnect.
    pub player: Handle,
    /// The world where it happened.
    pub world: String,
    /// The region of that world, when the player was in one.
    pub region: Option<loam_model::RegionKey>,
    /// The world the player came from (entered) or goes to (left); empty at
    /// join and at disconnect.
    pub other: String,
}

/// A message from another copy of the same plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusMessage {
    /// The world of the sending copy.
    pub from: String,
    /// The region of the sending copy, at region scope.
    pub from_region: Option<loam_model::RegionKey>,
    /// The sender's sequence number.
    pub seq: u64,
    /// The bytes.
    pub payload: Vec<u8>,
}

/// What a copy learns once, when it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeContext {
    /// The scope the copy runs at.
    pub scope: Scope,
    /// The world ID; empty at instance scope.
    pub world: String,
    /// The world handle; meaningless at instance scope.
    pub handle: Handle,
    /// The region key at region scope; `None` at the other scopes.
    pub region: Option<loam_model::RegionKey>,
}

impl ScopeContext {
    /// The context of the one copy at instance scope.
    #[must_use]
    pub const fn instance() -> Self {
        Self {
            scope: Scope::Instance,
            world: String::new(),
            handle: Handle {
                slot: u32::MAX,
                generation: 0,
            },
            region: None,
        }
    }
}

/// Makes the copies of a world-scope plugin, one for each world.
pub trait CopyFactory: Send {
    /// Starts a copy for a world and runs its `start` with the context.
    ///
    /// # Errors
    ///
    /// Why the copy did not start; the world runs without it.
    fn start(&self, context: &ScopeContext) -> Result<Box<dyn PluginInstance>, String>;
}

/// Everything for one plugin call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TickInput {
    /// The tick number.
    pub tick: u64,
    /// One entry for each query of the manifest.
    pub queries: Vec<QueryInput>,
    /// The events to decide, one batch for each type. A call with a batch is read-only.
    pub decide: Vec<Batch>,
    /// The results of events that the plugin reacts to.
    pub react: Vec<Reaction>,
    /// The apply hook of an event that the plugin defines.
    pub apply: Option<ApplyRequest>,
    /// The world events that the plugin subscribes to, for the worlds it sees.
    pub events: Vec<WorldEvent>,
    /// Bus messages sent in the last tick, sorted by source world, then sequence.
    pub messages: Vec<BusMessage>,
}

/// New rows for one component of one query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteColumn {
    /// The query that the rows belong to.
    pub query: String,
    /// The component.
    pub component: String,
    /// One row for each row of the query, one after another.
    pub data: Vec<u8>,
}

/// A request in the command buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// A line for the instance log.
    Log {
        /// 0 trace, 1 debug, 2 info, 3 warn, 4 error.
        level: u8,
        /// The text.
        message: String,
    },
    /// An event for the host: one that a plugin defines.
    Raise {
        /// The event ID.
        event: String,
        /// The payload.
        payload: Vec<u8>,
    },
}

/// What a plugin returns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TickOutput {
    /// Write columns, checked against the query's write list.
    pub writes: Vec<WriteColumn>,
    /// The command buffer.
    pub commands: Vec<Command>,
    /// The decisions for the batches of the input.
    pub decided: Vec<BatchDecisions>,
    /// The answer of the apply hook.
    pub verdict: Option<Verdict>,
    /// The call passed the soft deadline.
    pub overran: bool,
}

/// Why a call produced no output.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PluginFault {
    /// The copy trapped: a deadline, a memory limit or a bug. Its memory is lost.
    #[error("trap: {0}")]
    Trap(String),
    /// The plugin returned an error.
    #[error("{0}")]
    Failed(String),
}

/// A running plugin.
pub trait PluginInstance: Send {
    /// Runs one call.
    ///
    /// # Errors
    ///
    /// A trap or an error of the plugin. The kernel treats both as no decision.
    fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault>;

    /// The traps since the last call to this method. After a trap the
    /// instance has a new copy, so the kernel sends every column again.
    fn take_traps(&mut self) -> u32;

    /// The kernel turned the plugin off. Stop providing contracts.
    fn disabled(&mut self) {}

    /// Whether the copy exports the merge and split hooks. A copy without
    /// them loses its in-memory state when it is dropped
    /// ([ADR 0069](../../docs/adr/0069-merge-and-split-hooks.md)).
    fn has_hooks(&self) -> bool {
        false
    }

    /// Calls a hook of a region copy. The `-out` hooks return bytes; the
    /// `-in` hooks return none.
    ///
    /// # Errors
    ///
    /// The copy has no hooks, trapped or returned an error. A trap loses the
    /// state of this copy only.
    fn hook(&mut self, hook: &Hook<'_>) -> Result<Vec<u8>, PluginFault> {
        let _ = hook;
        Err(PluginFault::Failed(
            "the plugin has no region hooks".to_owned(),
        ))
    }
}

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
