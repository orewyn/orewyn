//! A check whose answer is needed (`closed = true`), and that fails on demand.

use orewyn::prelude::*;

/// Checks each text that a player types: it fails the call on `crash`, sets a text that is too
/// long on `long` and refuses `bad`. It fails for each line of the console and for `/version`.
#[orewyn::plugin(id = "test:acts-checked")]
#[derive(Default)]
pub(crate) struct CheckedActs;

/// Whether `text` is refused.
#[expect(clippy::panic, reason = "a test of a call that fails")]
fn refuses(text: &str) -> bool {
    if text.contains("crash") {
        panic!("a trap in the check")
    }
    text.contains("bad")
}

fn answer<E: Cancellable>(text: &str) -> Decisions<E> {
    if refuses(text) {
        Decisions::new().cancel()
    } else {
        Decisions::new()
    }
}

#[orewyn::handlers(id = "test:acts-checked")]
impl CheckedActs {
    #[orewyn::on("orewyn:player/chat")]
    fn chat(&mut self, _: &mut Ctx, ev: &PlayerChat) -> Decisions<PlayerChat> {
        if ev.message == "long" {
            return Decisions::new().set_message("x".repeat(300));
        }
        answer(&ev.message)
    }

    #[orewyn::react("orewyn:player/chat")]
    fn heard(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let _ = ctx.tell(r.event.player, &format!("heard {}", r.event.message));
    }

    #[orewyn::on("orewyn:player/command")]
    #[expect(clippy::panic, reason = "a test of a call that fails")]
    fn command(&mut self, _: &mut Ctx, ev: &PlayerCommand) -> Decisions<PlayerCommand> {
        if ev.player.is_none() {
            panic!("a trap at a line of the console")
        }
        // A line with no text of the player's, which the check cannot tell apart from others.
        assert!(!ev.line.starts_with("version"), "a trap at a command");
        answer(&ev.line)
    }

    #[orewyn::command("echo <text:text>", needs_player)]
    fn echo(&mut self, ctx: &mut Ctx, cmd: &Command, text: &str) -> Result<(), Error> {
        ctx.tell(cmd.player()?, &format!("echo {text}"))
    }

    /// A private message.
    #[orewyn::command("whisper <to:player> <what:message>", needs_player)]
    fn whisper(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        to: PlayerHandle,
        what: &str,
    ) -> Result<(), Error> {
        ctx.tell(to, what)
    }

    #[orewyn::on("orewyn:player/edit-sign")]
    fn sign(&mut self, _: &mut Ctx, ev: &PlayerEditSign) -> Decisions<PlayerEditSign> {
        answer(&ev.lines[0])
    }

    #[orewyn::on("orewyn:player/menu-text")]
    fn anvil(&mut self, _: &mut Ctx, ev: &PlayerMenuText) -> Decisions<PlayerMenuText> {
        answer(&ev.text)
    }

    #[orewyn::on("orewyn:player/dialog-answer")]
    fn form(&mut self, _: &mut Ctx, ev: &PlayerDialogAnswer) -> Decisions<PlayerDialogAnswer> {
        answer(ev.text("nick").unwrap_or_default())
    }

    #[orewyn::on("orewyn:player/sign-answer")]
    fn editor(&mut self, _: &mut Ctx, ev: &PlayerSignAnswer) -> Decisions<PlayerSignAnswer> {
        answer(&ev.lines.join("|"))
    }

    #[orewyn::on("orewyn:player/custom-click")]
    fn click(&mut self, _: &mut Ctx, ev: &PlayerCustomClick) -> Decisions<PlayerCustomClick> {
        answer(ev.payload.as_deref().unwrap_or_default())
    }

    #[orewyn::on("orewyn:player/edit-book")]
    fn book(&mut self, _: &mut Ctx, ev: &PlayerEditBook) -> Decisions<PlayerEditBook> {
        answer(ev.title.as_deref().unwrap_or_default())
    }

    #[orewyn::on("orewyn:player/creative-text")]
    fn item(&mut self, _: &mut Ctx, ev: &PlayerCreativeText) -> Decisions<PlayerCreativeText> {
        answer(&ev.texts.join(" "))
    }
}
