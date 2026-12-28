//! The threads of the plugins, which are apart from the workers
//! ([ADR-0790](../../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).

use std::sync::Arc;

use super::{Pool, cores};
use crate::kernel::tick::beside::{Beside, Kind};

impl Pool {
    /// Sets the number of threads that run plugins; 0 is as many as there are cores.
    #[must_use]
    pub fn with_plugin_threads(mut self, threads: usize) -> Self {
        self.plugin_threads = (threads > 0).then_some(threads);
        self
    }

    /// The threads that run plugins, started by the first ask; `None` when they did not
    /// start, and then the tick runs the plugins itself.
    pub(crate) fn plugins(&self) -> Option<Arc<Beside>> {
        let start = || {
            let threads = self.plugin_threads.unwrap_or_else(cores);
            Beside::new(threads, Kind::PLUGINS)
                .map(Arc::new)
                .inspect_err(|e| {
                    tracing::error!(
                        exception.message = %e,
                        "the plugin threads did not start; ticks run the plugins"
                    );
                })
                .ok()
        };
        self.plugins.get_or_init(start).clone()
    }
}
