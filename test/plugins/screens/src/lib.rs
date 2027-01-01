//! The test plugin of the book and the sign editor: it opens both and says what the player
//! did with them.
#![no_std]

use core::time::Duration;

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:screens")]
#[derive(Default)]
struct Screens;

#[orewyn::handlers(id = "test:screens")]
impl Screens {
    #[orewyn::command("screens <what:book|sign>", needs_player)]
    fn open(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        if what == "sign" {
            return ctx.open_sign_editor(player, 3, ["first", "", "", ""]);
        }
        let next = Text::plain("[Next]").on_click(7, "page two", 1, Duration::from_secs(60));
        ctx.open_book(player, &[next, Text::plain("The end")])
    }

    #[orewyn::react("orewyn:player/message-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMessageClick>) {
        let said = format!("clicked {} {}", r.event.id, r.event.data);
        let _ = ctx.tell(r.event.player, &said);
    }

    #[orewyn::react("orewyn:player/sign-answer")]
    fn typed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSignAnswer>) {
        let said = format!("sign {}: {}", r.event.editor, r.event.lines.join("|"));
        let _ = ctx.tell(r.event.player, &said);
    }

    #[orewyn::react("orewyn:player/answer-refused")]
    fn refused(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAnswerRefused>) {
        let a = &r.event;
        if a.plugin == "test:screens" {
            let _ = ctx.tell(a.player, &format!("refused {:?}", a.screen));
        }
    }
}
