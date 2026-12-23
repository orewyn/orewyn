//! The test plugin of the chat event (milestone 0.2.4).

use orewyn::prelude::*;

/// Hides messages that say `secret`, shouts those that start with `shout `,
/// and shows every message in a format of its own to everyone but Cat.
#[orewyn::plugin(id = "test:chat")]
#[derive(Default)]
pub(crate) struct Chat {
    cat: Option<PlayerHandle>,
}

#[orewyn::handlers(id = "test:chat")]
impl Chat {
    #[orewyn::react("orewyn:player/join")]
    fn joined(&mut self, _: &mut Ctx, r: &Reaction<PlayerJoin>) {
        if r.event.name == "Cat" {
            self.cat = Some(r.event.player);
        }
    }

    #[orewyn::on("orewyn:player/chat")]
    fn chat(&mut self, _: &mut Ctx, ev: &PlayerChat) -> Decisions<PlayerChat> {
        if ev.message == "secret" {
            return Decisions::new().cancel();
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
