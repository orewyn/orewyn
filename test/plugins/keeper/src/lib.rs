//! The test plugin of the harness that keeps players: `keep read|set|remove <uuid>` answers
//! with what the value of that player is, or why it cannot be had. Whoever joins is told the
//! value stored on them.
#![no_std]

use orewyn::Uuid;
use orewyn::prelude::*;

const KEY: &str = "test:keeper/visits";

#[orewyn::plugin(id = "test:keeper")]
#[derive(Default)]
struct Keeper;

#[orewyn::handlers(id = "test:keeper")]
impl Keeper {
    #[orewyn::react("orewyn:player/join")]
    fn greet(&mut self, ctx: &mut Ctx, joined: &Reaction<PlayerJoin>) -> Result<(), Error> {
        let data = ctx.player_data(&joined.event.uuid);
        let visits = data.ok().and_then(|d| d.get(KEY).and_then(|v| v.as_int()));
        ctx.tell(joined.event.player, &format!("welcome {visits:?}"))
    }

    #[orewyn::command("keep <what:read|set|remove> <uuid:word>")]
    fn keep(&mut self, ctx: &mut Ctx, _: &Command, what: &str, uuid: &str) -> String {
        let uuid: Uuid = match uuid.parse() {
            Ok(uuid) => uuid,
            Err(e) => return String::from(Error::message(&e)),
        };
        let done = match what {
            "set" => ctx.set_player_data(uuid, KEY, 7),
            "remove" => ctx.remove_player_data(uuid, KEY),
            _ => Ok(()),
        };
        match done.and_then(|()| ctx.player_data(uuid)) {
            Ok(data) if what == "read" => {
                format!("read {:?}", data.get(KEY).and_then(|v| v.as_int()))
            }
            Ok(_) => String::from(what),
            Err(e) => String::from(e.message()),
        }
    }
}
