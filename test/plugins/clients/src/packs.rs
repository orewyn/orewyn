//! The test plugin of the resource packs.

use orewyn::prelude::*;

const SHA1: &str = "da39a3ee5e6b4b0d3255bfef95601890afd80709";

/// Offers and removes packs as a player asks in chat: `two` offers the packs 0
/// and 1 (1 is required and has a prompt), `drop <n>` removes one, `http` asks
/// for a pack that the host refuses, and `boom` offers one, then traps. Says
/// each status in chat.
#[orewyn::plugin(id = "test:packs")]
#[derive(Default)]
pub(crate) struct Packs;

#[orewyn::handlers(id = "test:packs")]
impl Packs {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let player = r.event.player;
        let (word, rest) = r
            .event
            .message
            .split_once(' ')
            .unwrap_or((&r.event.message, ""));
        let pack = |url: &str| ResourcePack::new(url, SHA1);
        let done = match word {
            "two" => ctx
                .send_resource_pack(player, 0, &pack("https://a.test/a.zip"))
                .and_then(|()| {
                    let needed = pack("https://b.test/b.zip")
                        .required(true)
                        .prompt(Text::plain("For this arena"));
                    ctx.send_resource_pack(player, 1, &needed)
                }),
            "drop" => ctx.remove_resource_pack(player, rest.parse().unwrap_or(0)),
            "http" => ctx.send_resource_pack(player, 2, &pack("http://a.test/a.zip")),
            "boom" => {
                let _ = ctx.send_resource_pack(player, 0, &pack("https://a.test/a.zip"));
                panic!("a trap after a pack")
            }
            _ => return,
        };
        if let Err(e) = done {
            let _ = ctx.tell(player, &format!("{e}"));
        }
    }

    #[orewyn::react("orewyn:player/resource-pack")]
    fn answered(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerResourcePack>) {
        let e = r.event;
        if e.plugin == "test:packs" {
            let _ = ctx.tell(e.player, &format!("pack {} {:?}", e.pack, e.state));
        }
    }
}
