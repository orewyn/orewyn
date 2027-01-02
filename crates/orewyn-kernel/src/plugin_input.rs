//! The inputs that the kernel gives a plugin: query rows, columns, events, host messages.

use crate::kernel::split::{Part, Split, rows};
use orewyn_contracts::contracts::Handle;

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
    /// The ID of an `orewyn:world/` event.
    pub event: &'static str,
    /// The player's handle. It is stale after a disconnect.
    pub player: Handle,
    /// The world where it happened.
    pub world: String,
    /// The world the player came from (entered) or goes to (left); empty at
    /// join and at disconnect.
    pub other: String,
    /// The entity of an entity event.
    pub entity: Option<EventEntity>,
    /// The chunk of a chunk event, as `[x, z]`.
    pub chunk: Option<[i32; 2]>,
}

impl Split for Vec<WorldEvent> {
    fn split(&mut self, part: &Part) -> Self {
        rows(self, |e| part.has_world(&e.world))
    }

    fn join(&mut self, other: Self) {
        self.extend(other);
    }
}

/// The entity of an entity event.
#[derive(Debug, Clone, PartialEq)]
pub struct EventEntity {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// The plugin that spawned it, or empty.
    pub plugin: String,
    /// That plugin's number for it.
    pub number: u32,
    /// Its UUID.
    pub uuid: u128,
    /// Where it was.
    pub position: [f64; 3],
}

/// A position of an entity is finite.
impl Eq for EventEntity {}

/// An answer of a host service, a due timer or a change of the plugin's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostMessage {
    /// The host service that sent it, such as `host:database`.
    pub from: String,
    /// The number of the request that this answers, or 0.
    pub seq: u64,
    /// The bytes.
    pub payload: Vec<u8>,
}
