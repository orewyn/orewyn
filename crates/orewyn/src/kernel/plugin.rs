//! What the kernel gives a plugin and what it takes back. A WebAssembly
//! plugin (in `orewyn-host`) and a native foundation both implement
//! [`PluginInstance`], so the kernel never knows which it runs.

use crate::kernel::events::wire::{ApplyRequest, Batch, BatchDecisions, Reaction, Verdict};
use crate::model::{RegionKey, Section};

use crate::kernel::reload::{Code, Prepared, StateEntry};

pub use crate::kernel::plugin_input::{
    BusMessage, ColumnInput, QueryInput, ScopeContext, WorldEvent,
};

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
    /// Runs one call. The input is the callee's to take apart, so what crosses into a plugin
    /// is moved and not copied once more.
    ///
    /// # Errors
    ///
    /// A trap or an error of the plugin. The kernel treats both as no decision.
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault>;

    /// Gives the plugin what happened to its claimed blocks of one world, with the blocks in
    /// `level`.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_hook(
        &mut self,
        level: &mut Option<Box<crate::kernel::claims::Level>>,
        hook: crate::plugin::BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        let _ = (level, hook, seed, starts);
        Err(PluginFault::Failed("no behaviour".to_owned()))
    }

    /// A player right-clicks a claimed block; whether the plugin took the use.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn block_use(
        &mut self,
        level: &mut Option<Box<crate::kernel::claims::Level>>,
        seed: u64,
        at: u64,
        player: crate::plugin::contracts::Handle,
        face: u8,
        item: &str,
    ) -> Result<bool, PluginFault> {
        let _ = (level, seed, at, player, face, item);
        Err(PluginFault::Failed("no behaviour".to_owned()))
    }

    /// Asks the plugin that claims a station block what it does.
    ///
    /// # Errors
    ///
    /// A trap, the plugin's error, or no behaviour.
    fn station(
        &mut self,
        level: &mut Option<Box<crate::kernel::claims::Level>>,
        seed: u64,
        at: u64,
        question: &crate::kernel::claims::Question,
    ) -> Result<crate::kernel::claims::Answer, PluginFault> {
        let _ = (level, seed, at, question);
        Err(PluginFault::Failed("no behaviour".to_owned()))
    }

    /// The traps since the last call to this method. After a trap the
    /// instance has a new copy, so the kernel sends every column again.
    fn take_traps(&mut self) -> u32;

    /// The linear memory that the live copy holds; 0 for a native plugin.
    fn memory_bytes(&mut self) -> u64 {
        0
    }

    /// The kernel turned the plugin off. Stop providing contracts.
    fn disabled(&mut self) {}

    /// Whether the copy exports the merge and split hooks. A copy without
    /// them loses its in-memory state when it is dropped
    /// ([ADR 0069](../../docs/adr/0069-merge-and-split-hooks.md)).
    fn has_hooks(&self) -> bool {
        false
    }

    /// Calls the save hook of the live copy and returns its entries. `None`
    /// means the plugin exports no save hook.
    ///
    /// # Errors
    ///
    /// The hook trapped, returned an error or returned too much.
    fn save_state(&mut self) -> Result<Option<Vec<StateEntry>>, PluginFault> {
        Ok(None)
    }

    /// Saves the copy and keeps the result, for a restore after a trap. A
    /// failed save keeps the previous one and is logged.
    fn periodic_save(&mut self) {}

    /// Makes a new copy from `code`, restores `entries` (saved by version
    /// `from`) into it and returns it, not live. The live copy stays as it is.
    ///
    /// # Errors
    ///
    /// Why the new copy did not start or did not restore.
    fn prepare(
        &mut self,
        code: &Code,
        from: &str,
        entries: Vec<StateEntry>,
    ) -> Result<Prepared, String> {
        let _ = (code, from, entries);
        Err("the plugin cannot be reloaded".to_owned())
    }

    /// Migrates the rows of one component to the layout of the prepared copy.
    /// `bytes` holds `rows` rows of version `from`; the result holds `rows`
    /// rows of the new layout, in the same order.
    ///
    /// # Errors
    ///
    /// Why the migration failed: the plugin's error, a trap or no migration hook.
    fn migrate(
        &mut self,
        prepared: &mut Prepared,
        component: &str,
        from: u32,
        rows: u32,
        bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let _ = (prepared, component, from, rows, bytes);
        Err("the plugin cannot migrate components".to_owned())
    }

    /// Makes the prepared copy the live one and drops the old.
    fn commit(&mut self, prepared: Prepared) {
        let _ = prepared;
    }

    /// Restores entries into the live copy, for a plugin that starts again
    /// after it was removed.
    ///
    /// # Errors
    ///
    /// Why the restore failed.
    fn restore_state(&mut self, from: &str, entries: Vec<StateEntry>) -> Result<(), String> {
        let _ = (from, entries);
        Ok(())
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
