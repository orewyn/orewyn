//! What the kernel gives a plugin and what it takes back. A WebAssembly
//! plugin (in `loam-host`) and a native foundation both implement
//! [`PluginInstance`], so the kernel never knows which it runs.

use loam_model::{StatusDecision, StatusRequest};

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

/// Everything for one plugin call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TickInput {
    /// The tick number.
    pub tick: u64,
    /// One entry for each query of the manifest.
    pub queries: Vec<QueryInput>,
    /// The status requests of this tick, if the plugin subscribes.
    pub pings: Vec<StatusRequest>,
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
    /// An event for the host. 0.0.2 has no event that a plugin may raise.
    Raise {
        /// The event ID.
        event: String,
        /// The payload.
        payload: Vec<u8>,
    },
}

/// What a plugin returns.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TickOutput {
    /// Write columns, checked against the query's write list.
    pub writes: Vec<WriteColumn>,
    /// The command buffer.
    pub commands: Vec<Command>,
    /// One decision for each ping of the input, in order.
    pub decisions: Vec<StatusDecision>,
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
}
