//! The test plugin of the chat event (milestone 0.2.4).

use orewyn::message::{MessageLine, MessageType};
use orewyn::prelude::*;

/// Fails the call on `crash`, for the tests of a call that fails.
#[allow(clippy::panic, reason = "a test of a call that fails")]
fn trap_on_crash(message: &str) {
    if message == "crash" {
        panic!("a trap in the chat")
    }
}

/// Hides messages that say `secret`, shouts those that start with `shout `,
/// and shows every message in a format of its own to everyone but Cat. A
/// message that starts with `only ` decides the message alone, `mumble` takes
/// its sender out of the recipients, and `crash` traps, so that the call gives
/// no decision. `/pm` sends a private message on with its sender's signature,
/// and shouts one that starts with `shout `. `/unsay` removes the last chat
/// message, or the one with the ID that is given.
#[orewyn::plugin(id = "test:chat")]
#[derive(Default)]
pub(crate) struct Chat {
    cat: Option<PlayerHandle>,
    last: String,
}

#[orewyn::handlers(id = "test:chat")]
impl Chat {
    #[orewyn::react("orewyn:player/join")]
    fn joined(&mut self, _: &mut Ctx, r: &Reaction<PlayerJoin>) {
        if r.event.name == "Cat" {
            self.cat = Some(r.event.player);
        }
    }

    #[orewyn::react("orewyn:player/chat")]
    fn said(&mut self, _: &mut Ctx, r: &Reaction<PlayerChat>) {
        self.last.clone_from(&r.event.id);
    }

    #[orewyn::command("unsay [id:word]")]
    fn unsay(&mut self, ctx: &mut Ctx, _: &Command, id: Option<&str>) -> Result<(), Error> {
        ctx.delete_chat_message(id.unwrap_or(&self.last))
    }

    #[orewyn::command("pm <to:player> <message:message>", needs_player)]
    fn pm(
        &mut self,
        ctx: &mut Ctx,
        cmd: &Command,
        to: PlayerHandle,
        message: &str,
    ) -> Result<(), Error> {
        let from = cmd.player()?;
        let id = cmd.message().ok_or_else(|| Error::new("no message"))?;
        let text = match message.strip_prefix("shout ") {
            Some(rest) => rest.to_uppercase(),
            None => message.into(),
        };
        let name = Text::plain(ctx.player_name(from)?);
        let target = Text::plain(ctx.player_name(to)?);
        let mut line = MessageLine {
            kind: MessageType::Incoming,
            name: &name,
            target: None,
            text: &text,
        };
        ctx.send_player_message(to, id, &line)?;
        line.kind = MessageType::Outgoing;
        line.target = Some(&target);
        ctx.send_player_message(from, id, &line)
    }

    #[orewyn::on("orewyn:player/chat")]
    fn chat(&mut self, _: &mut Ctx, ev: &PlayerChat) -> Decisions<PlayerChat> {
        if ev.message == "secret" {
            return Decisions::new().cancel();
        }
        if let Some(rest) = ev.message.strip_prefix("only ") {
            return Decisions::new().set_message(rest);
        }
        trap_on_crash(&ev.message);
        if ev.message == "mumble" {
            return Decisions::new().remove_recipient(ev.player);
        }
        let format = text!("[{{name}}] ")
            .color("gold")
            .then(Text::plain("{message}"));
        let mut d = Decisions::new().set_format(format);
        if let Some(rest) = ev.message.strip_prefix("shout ") {
            d = d.set_message(rest.to_uppercase());
        }
        match self.cat {
            Some(cat) => d.remove_recipient(cat),
            None => d,
        }
    }
}

/// A chat plugin with `hold`: the lines wait while it does not answer. It picks
/// readers, takes none out, and traps on `crash`.
#[orewyn::plugin(id = "test:chat-held")]
#[derive(Default)]
pub(crate) struct Held;

#[orewyn::handlers(id = "test:chat-held")]
impl Held {
    #[orewyn::on("orewyn:player/chat")]
    fn chat(&mut self, _: &mut Ctx, ev: &PlayerChat) -> Decisions<PlayerChat> {
        trap_on_crash(&ev.message);
        Decisions::new()
    }
}
