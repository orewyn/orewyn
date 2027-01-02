//! What plugins do to run the instance, as `stop`, `save-all`, `save-off`, `save-on` and
//! `setidletimeout` do ([ADR-3416](../../../../docs/adr/ADR-3416-plugins-operate-the-instance.md)).

use crate::kernel::HostMessage;
use crate::kernel::InstanceOp;
use crate::kernel::saving::Asker;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Sender, Worlds};
use crate::model::Setting;

/// The sender of the answer of a save.
const OPERATE_SENDER: &str = "host:instance/operate";

impl Worlds {
    /// Asks to save everything, at the end of the tick, and gives the number of the request.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn save_instance(&self, by: &Sender<'_>) -> Result<u64, String> {
        let ticket = self.reply_ticket(by)?;
        self.operate(by, InstanceOp::Save(ticket))?;
        Ok(ticket)
    }
}

impl State {
    /// Stops the instance or sets what `host:instance/operate` sets.
    pub(crate) fn run_instance(&mut self, op: &InstanceOp) {
        match *op {
            InstanceOp::Stop => {
                tracing::info!(plugin.id = %self.asked.by, "a plugin stops the instance");
                self.stats.request_stop();
            }
            InstanceOp::Autosave(on) => {
                self.commands.access.live().set(Setting::Autosave(on));
                self.worlds.set_instance_facts(|facts| facts.autosave = on);
            }
            InstanceOp::IdleTimeout(minutes) => {
                let live = self.commands.access.live();
                live.set(Setting::PlayerIdleTimeout(minutes));
            }
            _ => {}
        }
    }

    /// Saves once for every request of `saves`.
    pub(crate) fn save_asked(&mut self, saves: Vec<(String, u64)>) {
        if !saves.is_empty() {
            self.ask_save(Asker::Plugins(saves));
        }
    }

    /// Tells each plugin how its save ended.
    pub(crate) fn tell_saved(&mut self, saves: Vec<(String, u64)>, complete: bool) {
        for (plugin, ticket) in saves {
            self.inboxes.entry(plugin).or_default().push(HostMessage {
                from: OPERATE_SENDER.to_owned(),
                seq: ticket,
                payload: vec![u8::from(complete)],
            });
        }
    }
}
