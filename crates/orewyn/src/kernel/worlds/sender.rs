//! Who asks something of the worlds.

/// The plugin that makes a request. Requests from different plugins are put in the order
/// of their IDs, so the order does not depend on which thread ran first.
#[derive(Debug, Clone, Copy)]
pub struct Sender<'a> {
    /// The plugin.
    pub plugin: &'a str,
    /// The number of the call of the plugin that asks, which a queued change carries; 0
    /// outside a call.
    pub call: u64,
}
