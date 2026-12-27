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

impl<'a> Sender<'a> {
    /// A request that no call of a plugin asked for.
    #[must_use]
    pub const fn outside_a_call(plugin: &'a str) -> Self {
        Self { plugin, call: 0 }
    }
}
