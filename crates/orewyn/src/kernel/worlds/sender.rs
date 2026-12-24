//! Who asks something of the worlds, what travels on the bus, and the limits on both.

/// The copy that makes a request: its plugin, world and region. Requests
/// from different copies are put in the order of their senders, so the
/// order does not depend on which thread ran first.
#[derive(Debug, Clone, Copy)]
pub struct Sender<'a> {
    /// The plugin.
    pub plugin: &'a str,
    /// The world of the copy; `None` at instance scope.
    pub world: Option<&'a str>,
    /// The region key of the copy; 0 below region scope.
    pub region: u64,
}

/// A message on the bus, as the sender gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The plugin that sent it; only copies of this plugin receive it.
    pub plugin: String,
    /// The world of the sending copy.
    pub from: String,
    /// The region of the sending copy; 0 below region scope.
    pub from_region: u64,
    /// The world of the receiving copy.
    pub to: String,
    /// The region of the receiving copy; 0 below region scope.
    pub to_region: u64,
    /// The sender's sequence number.
    pub seq: u64,
    /// The bytes.
    pub payload: Vec<u8>,
}

/// Limits of the bus and of the world count.
#[derive(Debug, Clone, Copy)]
pub struct WorldLimits {
    /// Most worlds, persistent and temporary.
    pub max_worlds: usize,
    /// Largest bus payload in bytes.
    pub bus_payload: usize,
    /// Most bus messages that one copy sends in one tick.
    pub bus_per_tick: u32,
}
