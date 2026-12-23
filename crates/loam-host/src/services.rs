//! What the host services that answer later work with. The default does nothing: a request
//! gets its ticket and no answer, which is what a replay needs, because the recording holds
//! the replies.

use crate::db::PluginDb;
use crate::locate::Locator;

/// The database and the structure search of an instance.
#[derive(Default)]
pub struct HostServices {
    /// `host:database`.
    pub database: PluginDb,
    /// `host:structures`.
    pub structures: Locator,
}
