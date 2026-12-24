//! The test plugin of the parts of the texts that events carry: the MOTD,
//! the chat format and the reason of a refused login.

use orewyn::prelude::*;

/// Sets every such text with a click or a hover, and tells a chatting player
/// the format that the reaction reads.
#[orewyn::plugin(id = "test:richevents")]
pub struct RichEvents;

#[orewyn::handlers(id = "test:richevents")]
impl RichEvents {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _: &mut Ctx, _: &StatusPing) -> Decisions<StatusPing> {
        Decisions::new().set_motd(text!("motd").hover(text!("Welcome")))
    }

    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        if ev.name != "Eve" {
            return Decisions::new();
        }
        let why = text!("why").open_url("https://example.org");
        Decisions::new().cancel().set_reason(why)
    }

    #[orewyn::on("orewyn:player/chat")]
    fn chat(&mut self, _: &mut Ctx, ev: &PlayerChat) -> Decisions<PlayerChat> {
        let format = if ev.message == "unknown" {
            text!("x").hover_item("no_such_item", 1)
        } else {
            text!("[{{name}}]")
                .hover(text!("Ann").hover_item("diamond", 1))
                .run_command("/msg")
                .then(Text::plain("{message}"))
        };
        // A format alone reaches nobody (orewyn/orewyn#972).
        Decisions::new().set_format(format).add_recipient(ev.player)
    }

    #[orewyn::react("orewyn:player/chat")]
    fn said(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        for value in r.values("format") {
            if let Value::Text(format) = value {
                let _ = ctx.tell_styled(r.event.player, format);
            }
        }
    }
}
