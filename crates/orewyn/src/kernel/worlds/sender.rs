//! Who asks something of the worlds.

/// The plugin that makes a request. Requests from different plugins are put in the order
/// of their IDs, so the order does not depend on which thread ran first.
#[derive(Debug, Clone, Copy)]
pub struct Sender<'a> {
    /// The plugin.
    pub plugin: &'a str,
}
