//! Saying what a command changed.

use super::Command;
use crate::ctx::Ctx;
use crate::text::Text;
use crate::world::host::display::write;

impl Command<'_> {
    /// Answers a command that changed something, as vanilla's commands do. The sender
    /// hears `message` unless the game rule `send_command_feedback` is off. The other
    /// operators see it as a grey line. The log gets it while `log_admin_commands` is
    /// on. Use it instead of returning the message. Needs `host:display/write`.
    pub fn succeed(&self, ctx: &mut Ctx, message: impl Into<Text>) {
        let message = message.into();
        let Some(source) = self.source else {
            self.reply(ctx, message);
            return;
        };
        let [sender, executor] = super::run::uuids(source);
        // Fails only without the grant or for a text over 32 KiB.
        let _ = write::command_success(
            &sender,
            &executor,
            &source.world,
            source.heard as u8,
            self.console.unwrap_or(0),
            &message.to_wire(),
        );
    }
}
