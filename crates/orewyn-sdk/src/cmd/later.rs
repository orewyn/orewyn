//! What a command says to its sender, also in a later tick.

use super::Command;
use crate::ctx::Ctx;
use crate::events::CommandHeard;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::display::write;

/// Who a command answers. [`Command::later`] gives one to keep until the answer is there,
/// for example until `#[orewyn::data_read]`.
#[derive(Debug, Clone)]
pub struct Later {
    sender: Option<PlayerHandle>,
    console: Option<u32>,
    /// A sign or a function ran the command, which vanilla runs in silence.
    silent: bool,
}

impl Later {
    /// Sends the sender a message. Needs `host:display/write`.
    pub fn reply(&self, ctx: &mut Ctx, message: impl Into<Text>) {
        if self.silent {
            return;
        }
        let message = message.into();
        // The sender can have left between typing and now.
        let _ = match (self.sender, self.console) {
            (Some(player), _) => ctx.tell_styled(player, &message),
            (None, Some(console)) => ctx.answer_console(console, &message),
            (None, None) => Ok(()),
        };
    }

    /// Gives the command the number that `return run` reads. Without this, a command
    /// that returns no error gives 1. Needs `host:display/write`.
    pub fn set_result(&self, ctx: &mut Ctx, value: i32) {
        if let Some(console) = self.console {
            // Fails only without the grant.
            let _ = ctx.command_result(console, value);
        }
    }

    /// Ends the command: RCON gets what was said to it. Call it after the last reply,
    /// without this call, RCON waits 100 ticks. Needs `host:display/write`.
    pub fn done(self, ctx: &mut Ctx) {
        let _ = ctx;
        if let Some(console) = self.console {
            // Fails only without the grant.
            let _ = write::command_done(console);
        }
    }
}

impl Command<'_> {
    /// Sends the sender a message. A method that returns its message does not
    /// need this. Use it to say more than one thing. Needs
    /// `host:display/write`.
    pub fn reply(&self, ctx: &mut Ctx, message: impl Into<Text>) {
        self.answered().reply(ctx, message);
    }

    /// Gives the command the number that `return run` reads. Without this, a command
    /// that returns no error gives 1. Needs `host:display/write`.
    pub fn set_result(&self, ctx: &mut Ctx, value: i32) {
        self.answered().set_result(ctx, value);
    }

    /// Keeps the command open to answer it in a later tick. RCON and standard input then
    /// wait for [`Later::done`], at most 100 ticks. Call it in the command method, after
    /// the calls that can fail. A command that `execute` or a function runs does not wait.
    /// Needs `host:display/write`.
    #[must_use]
    pub fn later(&self, ctx: &mut Ctx) -> Later {
        let _ = ctx;
        if let Some(console) = self.console {
            // Fails only without the grant.
            let _ = write::command_wait(console);
        }
        self.answered()
    }

    fn answered(&self) -> Later {
        Later {
            sender: self.sender,
            console: self.console,
            silent: self.sign.is_some() || self.heard() == CommandHeard::Nothing,
        }
    }
}
