//! The test plugin of the pause menu's links.

use orewyn::prelude::*;

/// Sets links as a player asks in chat: `own <url>` and `clear` for that
/// player, `all <url>` and `clear-all` for everyone. Says what the host refused.
#[orewyn::plugin(id = "test:links")]
#[derive(Default)]
pub(crate) struct Links;

#[orewyn::handlers(id = "test:links")]
impl Links {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        let (word, url) = r
            .event
            .message
            .split_once(' ')
            .unwrap_or((&r.event.message, ""));
        let done = match word {
            "own" => ctx.server_links(player, &[("website", url), ("My page", url)]),
            "all" => ctx.server_links_for_everyone(&[("Vote", url)]),
            "clear" => ctx.clear_server_links(player),
            "clear-all" => ctx.clear_server_links_for_everyone(),
            _ => return,
        };
        if let Err(e) = done {
            let _ = ctx.tell(player, &format!("{e}"));
        }
    }
}
