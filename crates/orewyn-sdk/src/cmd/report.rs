//! Saying what a command changed.

use alloc::string::String;

use super::Command;
use crate::ctx::Ctx;
use crate::events::CommandHeard;
use crate::text::Text;
use crate::world::host::display::write;

impl Command<'_> {
    /// Answers a command that changed something, as vanilla's commands do: the sender
    /// hears `message` unless the game rule `send_command_feedback` is off, the other
    /// operators see it as a grey line, and the log gets it while `log_admin_commands` is
    /// on. Use it instead of returning the message. Needs `host:display/write`.
    pub fn succeed(&self, ctx: &mut Ctx, message: impl Into<Text>) {
        let message = message.into();
        let Some(source) = self.source else {
            self.reply(ctx, message);
            return;
        };
        let uuid =
            |e: &Option<super::Entity>| e.as_ref().map_or_else(String::new, |e| e.uuid.clone());
        let heard = match source.heard {
            CommandHeard::All => 0,
            CommandHeard::NoFailures => 1,
            CommandHeard::Nothing => 2,
        };
        // Fails only without the grant or for a text over 32 KiB.
        let _ = write::command_success(
            &uuid(&source.sender),
            &uuid(&source.executor),
            &source.world,
            heard,
            self.console.unwrap_or(0),
            &message.to_wire(),
        );
    }
}
