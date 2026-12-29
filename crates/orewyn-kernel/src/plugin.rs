//! What the kernel gives a plugin and what it takes back. A WebAssembly
//! plugin (in `orewyn-host`) and a native plugin both implement
//! [`PluginInstance`], so the kernel never knows which it runs.

use crate::kernel::events::wire::{ApplyRequest, Batch, BatchDecisions, Reaction, Verdict};
use crate::kernel::reload::{Code, Prepared};

pub use crate::kernel::plugin_input::{ColumnInput, HostMessage, QueryInput, WorldEvent};

/// Raised by a plugin that trapped, so that a tick without a trap asks no plugin.
pub type TrapSignal = std::sync::Arc<std::sync::atomic::AtomicBool>;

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
    /// The answers of host services and the due timers.
    pub messages: Vec<HostMessage>,
    /// `orewyn:instance/tick`, when this call carries it: the ticks that the event stands for.
    pub ticked: Option<u32>,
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
    /// The tick waited for the hard deadline and stopped. The handler goes on.
    #[error("no answer within the hard deadline")]
    Late,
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

    /// Whether the plugin has a tick system, so that every tick calls it.
    fn ticks(&self) -> bool {
        false
    }

    /// The calls of a plugin that claims blocks; `None` for one that cannot.
    fn claimed(&mut self) -> Option<&mut dyn crate::kernel::claims::ClaimedBlocks> {
        None
    }

    /// The traps since the last call to this method. After a trap the
    /// instance has a new copy, so the kernel sends every column again.
    fn take_traps(&mut self) -> u32;

    /// Why the plugin trapped first, for the test harness.
    fn first_trap(&self) -> Option<String> {
        None
    }

    /// Starts a copy where one did not start before. `true` when a copy started late, so the
    /// kernel sends every column again.
    fn revive(&mut self) -> bool {
        false
    }

    /// How long the tick waits for a call in step of this plugin, where it asked for more than
    /// the instance's `hard-deadline-ms`.
    fn deadline(&self) -> Option<std::time::Duration> {
        None
    }

    /// Takes the signal to raise on a trap. The kernel calls [`PluginInstance::take_traps`]
    /// only in a tick where a plugin raised it.
    fn report_traps(&mut self, signal: &TrapSignal);

    /// The linear memory that the live copy holds; 0 for a native plugin.
    fn memory_bytes(&mut self) -> u64 {
        0
    }

    /// The plugin left the schedule. Stop providing contracts.
    fn disabled(&mut self) {}

    /// Starts or ends a pause: while it lasts, a call to a contract of the plugin answers
    /// that it is unavailable.
    fn pause(&mut self, paused: bool) {
        let _ = paused;
    }

    /// Calls the save hook of the live copy and returns its state. `None`
    /// means the plugin exports no save hook.
    ///
    /// # Errors
    ///
    /// The hook trapped, returned an error or returned too much.
    fn save_state(&mut self) -> Result<Option<Vec<u8>>, PluginFault> {
        Ok(None)
    }

    /// Saves the copy and keeps the result, for a restore after a trap. A
    /// failed save keeps the previous one and is logged.
    fn periodic_save(&mut self) {}

    /// Makes a new copy from `code`, restores `state` (saved by version
    /// `from`) into it and returns it, not live. The live copy stays as it is.
    ///
    /// # Errors
    ///
    /// Why the new copy did not start or did not restore.
    fn prepare(&mut self, code: &Code, from: &str, state: Vec<u8>) -> Result<Prepared, String> {
        let _ = (code, from, state);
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

    /// Restores state into the live copy, for a plugin that starts again
    /// after it was removed.
    ///
    /// # Errors
    ///
    /// Why the restore failed.
    fn restore_state(&mut self, from: &str, state: Vec<u8>) -> Result<(), String> {
        let _ = (from, state);
        Ok(())
    }
}
