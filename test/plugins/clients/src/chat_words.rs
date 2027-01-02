//! The test plugins of the chat suggestion words.

use orewyn::prelude::*;

/// Changes its words as a player says in chat: `<plugin> <add|remove|set> words`.
/// `<plugin> full` adds more words than the limit. Says what the host refused.
fn change(name: &str, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
    let player = r.event.player;
    let mut said = r.event.message.split(' ');
    if said.next() != Some(name) {
        return;
    }
    let call = said.next();
    let words: Vec<&str> = said.collect();
    let done = match call {
        Some("add") => ctx.add_chat_words(player, &words),
        Some("remove") => ctx.remove_chat_words(player, &words),
        Some("set") => ctx.set_chat_words(player, &words),
        Some("full") => {
            let many: Vec<_> = (0..1025).map(|n| format!("w{n}")).collect();
            let many: Vec<&str> = many.iter().map(|w| w.as_str()).collect();
            ctx.add_chat_words(player, &many)
        }
        _ => return,
    };
    if let Err(e) = done {
        let _ = ctx.tell(player, &format!("{e}"));
    }
}

#[orewyn::plugin(id = "test:emotes")]
#[derive(Default)]
pub(crate) struct Emotes;

#[orewyn::handlers(id = "test:emotes")]
impl Emotes {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        change("emotes", ctx, r);
    }
}

#[orewyn::plugin(id = "test:channels")]
#[derive(Default)]
pub(crate) struct Channels;

#[orewyn::handlers(id = "test:channels")]
impl Channels {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        change("channels", ctx, r);
    }
}
