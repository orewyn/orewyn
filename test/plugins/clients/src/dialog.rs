//! The test plugin of `host:dialogs`.

use orewyn::prelude::*;

use crate::joined;

fn form() -> Dialog {
    Dialog::new(text!("Join"))
        .body(Text::plain("Pick a team."))
        .input(DialogInput::text("nick", text!("Nickname"), 8))
        .input(DialogInput::choice(
            "team",
            text!("Team"),
            [("red", text!("Red")), ("blue", text!("Blue"))],
        ))
        .input(DialogInput::checkbox("ready", text!("Ready")))
        .input(DialogInput::slider("size", text!("Size"), 1.0, 5.0, 1.0))
        .button(text!("Play"))
        .button_with_tooltip(text!("Leave"), text!("Not now"))
}

/// Shows each player who joins a form, says what the host refuses and what the
/// player answers, and closes the form on the second button.
#[orewyn::plugin(id = "test:form")]
pub struct Form;

#[orewyn::handlers(id = "test:form")]
impl Form {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        if let Err(e) = ctx.show_dialog(event.player, 2, &Dialog::new(text!("x"))) {
            let _ = ctx.tell(event.player, &format!("{e}"));
        }
        for command in ["help", "say $(nobody)"] {
            let button = DialogButton::new(text!("Go")).run_command(command);
            if let Err(e) = ctx.show_dialog(event.player, 2, &Dialog::notice(text!("x"), button)) {
                let _ = ctx.tell(event.player, &format!("{e}"));
            }
        }
        let _ = ctx.show_dialog(event.player, 1, &form());
    }

    #[orewyn::react("orewyn:player/dialog-answer")]
    fn answered(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDialogAnswer>) {
        let a = &r.event;
        if a.plugin != "test:form" {
            return;
        }
        let text = format!(
            "answer {} {} {} {} {} {}",
            a.dialog,
            a.button,
            a.text("nick").unwrap_or("-"),
            a.text("team").unwrap_or("-"),
            a.flag("ready").unwrap_or(false),
            a.number("size").unwrap_or(0.0),
        );
        let _ = ctx.tell(a.player, &text);
        if a.button == 1 {
            // Showing it again and closing it leaves no dialog to answer.
            let _ = ctx.show_dialog(a.player, 1, &form());
            let _ = ctx.close_dialog(a.player, 1);
        }
    }

    #[orewyn::react("orewyn:player/answer-refused")]
    fn refused(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerAnswerRefused>) {
        let a = &r.event;
        if a.plugin == "test:form" {
            let _ = ctx.tell(a.player, &format!("refused {:?}", a.screen));
        }
    }
}
