//! Publishes the view that plugins read, and tells those that wait for it
//! ([ADR i1594](../../../../../docs/adr/i1594-plugins-read-a-published-view.md)).

use crate::kernel::plugin_input::HostMessage;
use crate::kernel::tick::State;

/// Ticks between two looks at the memory that kept views hold.
const CHECK_EVERY: u64 = 20;

/// The sender of the messages: a plugin handles them as it handles its timers.
const TIMERS: &str = "host:schedule/timers";

impl State {
    /// The end of a tick: publishes, and takes away the views that hold too much.
    pub(crate) fn publish_views(&mut self) {
        if self.tick.is_multiple_of(CHECK_EVERY) {
            let moved = self.worlds.drop_heavy_views(self.cfg.view_memory);
            self.tell_views(moved);
        }
        self.tell_applied();
    }

    /// Publishes what was just applied, and tells the plugins that wait for it.
    pub(crate) fn tell_applied(&mut self) {
        let applied = self.worlds.publish_applied();
        self.tell_views(applied);
    }

    fn tell_views(&mut self, names: Vec<(String, String)>) {
        for (plugin, name) in names {
            self.inboxes.entry(plugin).or_default().push(HostMessage {
                from: TIMERS.to_owned(),
                seq: 0,
                payload: name.into_bytes(),
            });
        }
    }
}
