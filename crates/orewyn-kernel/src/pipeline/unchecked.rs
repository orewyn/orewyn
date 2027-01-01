//! A plugin whose answer is needed: which items need the answer, and for those that got none,
//! the player is told, chat may wait and the admin is alerted once
//! ([ADR-3521](../../../../docs/adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).

use orewyn_contracts::EventDef;
use orewyn_contracts::contracts::Handle;

use super::done::text;
use crate::kernel::events::chain::Fault;
use crate::kernel::events::state::{Core, Work};
use crate::kernel::events::wire::{ActCall, Body, ClientEvent, PlayerAct};
use crate::kernel::tick::State;
use crate::model::{ClientAction, PlayerCommand};

/// The ticks without a missing answer after which the next one raises an alert again:
/// 1 minute.
const CALM: u64 = 60 * 20;

/// The ticks between two notices about anvil text or a custom click: 5 seconds.
const NOTICE: u64 = 5 * 20;

/// The event of a command.
const COMMAND: &str = "orewyn:player/command";

impl State {
    /// The items, by index, that need the answer of a plugin that checks them. A line of the
    /// console needs none: it is how an admin mends what is broken. Nor does a command of a
    /// player with no free text, so that operators are not locked out
    /// ([ADR-3525](../../../../docs/adr/ADR-3525-commands-without-free-text-need-no-answer.md)).
    pub(super) fn needing_answer(&self, def: &EventDef, items: &[&Core]) -> Vec<usize> {
        let needs = |core: &Core| match &core.body {
            Body::Console(_) => false,
            Body::Client(e) if def.id == COMMAND => self.line_has_free_text(e),
            _ => true,
        };
        let of = items.iter().enumerate().filter(|(_, core)| needs(core));
        of.map(|(k, _)| k).collect()
    }

    /// Alerts the admin when a plugin begins to leave needed answers out. While it goes on,
    /// it raises no other alert, however many texts it is asked about.
    pub(super) fn alert_unanswered(&mut self, def: &EventDef, faults: &[Fault]) {
        let missed = |f: &&Fault| f.is_unanswered() && !f.needed.is_empty();
        for f in faults.iter().filter(missed) {
            let plugin = &f.origin.plugin;
            let last = self
                .diagnostics
                .unanswered
                .insert(plugin.clone(), self.tick);
            if last.is_none_or(|at| at + CALM <= self.tick) {
                tracing::error!(
                    target: "orewyn::alert",
                    { plugin.id = %plugin, plugin.event.id = %def.id },
                    "a required check gives no valid answer; what it checks is refused"
                );
            }
        }
    }

    /// Ends a cancelled action of a client. A chat line that a plugin with `hold` did not
    /// answer about waits instead.
    pub(super) fn cancel_client(&mut self, e: &ClientEvent, work: &Work) {
        match &e.action {
            ClientAction::Chat(said) if self.chat_is_held(work) => {
                if let Some(sender) = self.handles.resolve(e.player) {
                    self.hold_chat(sender, said);
                }
                return;
            }
            ClientAction::Chat(_)
            | ClientAction::Command(_)
            | ClientAction::DialogAnswer(_)
            | ClientAction::SignAnswer(_) => self.tell_refused(e.player, work),
            // Each key in an anvil is an event of its own, so the notice of a check that
            // gave no answer is said only now and then.
            // ponytail: a reason is said for each refused key; limit it like the notice if
            // players find that noisy.
            ClientAction::MenuText(_)
                if text(&work.resolution, "reason").is_some()
                    || !self.was_told_lately(e.player, work) =>
            {
                self.tell_refused(e.player, work);
            }
            // A click with no payload, as on a sign, holds nothing that the player typed.
            ClientAction::CustomClick(c)
                if text(&work.resolution, "reason").is_some()
                    || c.sign.is_none()
                        && c.payload.is_some()
                        && !self.was_told_lately(e.player, work) =>
            {
                self.tell_refused(e.player, work);
            }
            _ => {}
        }
        self.refuse_answer(e);
        self.cancel_action(e);
    }

    /// Whether `player` got this notice for anvil text or a custom click within the last [`NOTICE`] ticks. If
    /// not, and it gets one now, this remembers it.
    fn was_told_lately(&mut self, player: Handle, work: &Work) -> bool {
        if work.closed_by.is_empty() {
            return false;
        }
        let now = self.tick;
        let told = &mut self.diagnostics.told_unchecked;
        told.retain(|_, at| *at + NOTICE > now);
        let lately = told.contains_key(&player);
        told.entry(player).or_insert(now);
        lately
    }

    /// Tells a player why their sign, book, anvil name or item was not used.
    pub(super) fn tell_refused_act(&mut self, call: &ActCall, work: &Work) {
        if matches!(
            call.act,
            PlayerAct::EditSign { .. }
                | PlayerAct::EditBook { .. }
                | PlayerAct::RenameItem { .. }
                | PlayerAct::CreativeText { .. }
        ) {
            self.tell_refused(call.player, work);
        }
    }

    /// Tells a player the reason that a plugin gave for refusing their text, or that it was
    /// not checked.
    fn tell_refused(&mut self, player: Handle, work: &Work) {
        let Some(reason) = text(&work.resolution, "reason") else {
            self.tell_unchecked(player, work);
            return;
        };
        if let Some(player) = self.handles.resolve(player) {
            self.send_command(player, PlayerCommand::Message(reason));
        }
    }

    fn tell_unchecked(&mut self, player: Handle, work: &Work) {
        if work.closed_by.is_empty() {
            return;
        }
        if let Some(player) = self.handles.resolve(player) {
            let why = "Your text could not be checked, so it was not used. Try again soon";
            self.tell_sender(player, why);
        }
    }
}
