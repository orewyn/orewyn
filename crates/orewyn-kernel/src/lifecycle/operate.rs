//! What plugins do to run the instance, as `stop`, `save-all`, `save-off`, `save-on` and
//! `setidletimeout` do ([ADR-3416](../../../../docs/adr/ADR-3416-plugins-operate-the-instance.md)).

use crate::kernel::HostMessage;
use crate::kernel::tick::State;
use crate::kernel::ticking::TickChange;
use crate::kernel::worlds::{Op, Sender, Worlds};
use crate::model::Setting;

/// The sender of the answer of a save.
const OPERATE_SENDER: &str = "host:instance/operate";

/// What a plugin asks of the instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Operation {
    /// Stops the instance.
    Stop,
    /// Saves everything, for the request with this number.
    Save(u64),
    /// Whether the worlds are saved between ticks.
    Autosave(bool),
    /// The minutes after which an idle player is kicked; 0 kicks none.
    IdleTimeout(u32),
    /// Sets the ticks, for `host:instance/manage`.
    Ticks(TickChange),
}

impl Worlds {
    /// Asks to operate the instance, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn operate(&self, by: &Sender<'_>, operation: Operation) -> Result<(), String> {
        self.push(by, Op::Operate(operation))
    }

    /// Asks to save everything, at the end of the tick, and gives the number of the request.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn save_instance(&self, by: &Sender<'_>) -> Result<u64, String> {
        let ticket = self.reply_ticket(by)?;
        self.operate(by, Operation::Save(ticket))?;
        Ok(ticket)
    }
}

impl State {
    /// Applies what a plugin asked for. A save waits in `saves` for the other changes of the
    /// same point.
    pub(crate) fn operate(&mut self, operation: Operation, saves: &mut Vec<(String, u64)>) {
        match operation {
            Operation::Stop => {
                tracing::info!(plugin.id = %self.asked.by, "a plugin stops the instance");
                self.stats.request_stop();
            }
            Operation::Save(ticket) => saves.push((self.asked.by.clone(), ticket)),
            Operation::Autosave(on) => {
                self.commands.access.live().set(Setting::Autosave(on));
                self.worlds.set_instance_facts(|facts| facts.autosave = on);
            }
            Operation::IdleTimeout(minutes) => {
                let live = self.commands.access.live();
                live.set(Setting::PlayerIdleTimeout(minutes));
            }
            Operation::Ticks(change) => self.change_ticks(change),
        }
    }

    /// Saves once for every request of `saves`, and tells each plugin how it ended.
    pub(crate) fn save_asked(&mut self, saves: Vec<(String, u64)>) {
        if saves.is_empty() {
            return;
        }
        let complete = self.save_now();
        for (plugin, ticket) in saves {
            self.inboxes.entry(plugin).or_default().push(HostMessage {
                from: OPERATE_SENDER.to_owned(),
                seq: ticket,
                payload: vec![u8::from(complete)],
            });
        }
    }
}
