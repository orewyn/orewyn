//! Commands whose answer comes after the line that ran them, which a player hears when it is
//! there and RCON waits for.

use tokio::sync::oneshot;

use crate::kernel::tick::State;

/// The RCON client that waits for what a line says.
pub(crate) type Reply = Option<oneshot::Sender<String>>;

/// What the line that runs now started.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Held {
    Locate,
    Place(u64),
}

impl State {
    /// Whether a command of this sender may answer after its line has run: the lines of a
    /// function go on with what they did.
    pub(super) fn may_answer_later(&self, player: bool) -> bool {
        !self.functions.inside() && (player || self.consoles.answer.is_some())
    }

    /// Keeps the RCON client of the line that just ran until its command has answered; gives it
    /// back if the line answered at once.
    pub(crate) fn hold_for_later(&mut self, reply: Reply) -> Reply {
        match self.held.take() {
            None => return reply,
            Some(Held::Locate) => {
                if let Some(locating) = &mut self.locating {
                    locating.reply = reply;
                }
            }
            Some(Held::Place(ticket)) => self.placements.hold(ticket, reply),
        }
        None
    }

    /// Runs `say` and gives what it tells the console to `reply`.
    pub(super) fn answer_later(&mut self, reply: Reply, say: impl FnOnce(&mut Self)) {
        let before = self.consoles.answer.replace(String::new());
        say(self);
        let said = std::mem::replace(&mut self.consoles.answer, before).unwrap_or_default();
        if let Some(reply) = reply {
            // The client that asked may have gone.
            let _ = reply.send(said);
        }
    }
}
