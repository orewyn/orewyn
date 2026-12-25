//! The test plugin of every kind of dialog.

use orewyn::prelude::*;

use crate::joined;

fn button(label: &str) -> DialogButton {
    DialogButton::new(Text::plain(label))
}

fn notice() -> Dialog {
    Dialog::notice(text!("Rules"), button("Read"))
        .item(Item::new("bread").count(8), Some(text!("Lunch")))
        .input(DialogInput::text("note", text!("Note"), 32).multiline(3, 60))
}

fn confirmation() -> Dialog {
    Dialog::confirmation(
        text!("Visit?"),
        button("Open").open_url("https://example.org/rules"),
        button("No"),
    )
}

fn actions() -> Dialog {
    let more = Dialog::notice(text!("More"), button("Back"));
    Dialog::new(text!("Actions"))
        .input(DialogInput::text("place", text!("Place"), 16))
        .button(button("Copy").copy("orewyn.example"))
        .button(button("Suggest").suggest("/help"))
        .button(button("Help").run_command("help"))
        .button(button("Warp").run_command("warp $(place)"))
        .button(button("More").show(7, more))
        .button(button("Done"))
        .exit(button("Close").nothing())
        .close_with_escape(false)
        .after_action(AfterAction::Wait)
}

fn list() -> Dialog {
    let entry = |name: &str| {
        Dialog::notice(Text::plain(name), button("Pick")).external_title(Text::plain(name))
    };
    Dialog::list(text!("Kits"), [(8, entry("Archer")), (9, entry("Miner"))])
        .exit(button("Leave"))
        .after_action(AfterAction::None)
}

/// Shows one type of dialog after another: each answer brings the next.
#[orewyn::plugin(id = "test:screens")]
pub struct Screens;

#[orewyn::handlers(id = "test:screens")]
impl Screens {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            let _ = ctx.show_dialog(event.player, 1, &notice());
        }
    }

    #[orewyn::react("orewyn:player/dialog-answer")]
    fn answered(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDialogAnswer>) {
        let a = &r.event;
        if a.plugin != "test:screens" {
            return;
        }
        let note = a.text("note").unwrap_or("-").replace('\n', "/");
        let _ = ctx.tell(
            a.player,
            &format!("answer {} {} {note}", a.dialog, a.button),
        );
        let next = match a.dialog {
            1 => confirmation(),
            2 => actions(),
            3 => list(),
            // An entry of the list; the list itself stays open.
            9 => Dialog::server_links(text!("Links")).exit(button("Bye")),
            _ => return,
        };
        let number = if a.dialog == 9 { 5 } else { a.dialog + 1 };
        let _ = ctx.show_dialog(a.player, number, &next);
    }
}
