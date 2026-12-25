//! The inputs that the kernel gives a plugin: query rows, columns, events, bus messages and scope.

use crate::plugin::Scope;
use crate::plugin::contracts::Handle;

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
    /// The region of that world, when the player was in one.
    pub region: Option<crate::model::RegionKey>,
    /// The world the player came from (entered) or goes to (left); empty at
    /// join and at disconnect.
    pub other: String,
    /// The entity of an entity event.
    pub entity: Option<EventEntity>,
    /// The chunk of a chunk event, as `[x, z]`.
    pub chunk: Option<[i32; 2]>,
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

/// A message from another copy of the same plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusMessage {
    /// The world of the sending copy.
    pub from: String,
    /// The region of the sending copy, at region scope.
    pub from_region: Option<crate::model::RegionKey>,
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
    pub region: Option<crate::model::RegionKey>,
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
