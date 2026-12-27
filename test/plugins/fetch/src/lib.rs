//! `/get <url>` and `/post <url>` send a request and tell the caller what came of it.
//! `/toobig <url>` sends a body over the limit.
#![no_std]

use orewyn::http::{MAX_SENT_BODY, Outgoing, Response};
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Fetch {
    /// The open requests and who asked.
    open: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers]
impl Fetch {
    #[orewyn::command("get <url:text>")]
    fn get(&mut self, ctx: &mut Ctx, cmd: &Command, url: &str) -> Result<(), Error> {
        self.send(ctx, cmd.player()?, &Outgoing::get(url))
    }

    #[orewyn::command("post <url:text>")]
    fn post(&mut self, ctx: &mut Ctx, cmd: &Command, url: &str) -> Result<(), Error> {
        let request = Outgoing::post(url, "text/plain", "hi").header("x-ask", "yes");
        self.send(ctx, cmd.player()?, &request)
    }

    #[orewyn::command("toobig <url:text>")]
    fn too_big(&mut self, ctx: &mut Ctx, cmd: &Command, url: &str) -> Result<(), Error> {
        let request = Outgoing::post(url, "text/plain", vec![0; MAX_SENT_BODY + 1]);
        self.send(ctx, cmd.player()?, &request)
    }

    #[orewyn::http_reply]
    fn answered(&mut self, ctx: &mut Ctx, reply: &Answer<Response>) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        let said = match &reply.result {
            Ok(r) => format!(
                "{} {}",
                r.status,
                core::str::from_utf8(&r.body).unwrap_or("?")
            ),
            Err(why) => why.message().into(),
        };
        if let Err(e) = ctx.tell(player, &said) {
            ctx.warn(e.message());
        }
    }
}

impl Fetch {
    fn send(
        &mut self,
        ctx: &mut Ctx,
        player: PlayerHandle,
        request: &Outgoing,
    ) -> Result<(), Error> {
        match ctx.send_http(request) {
            Ok(ticket) => self.open.push((ticket, player)),
            Err(e) => ctx.tell(player, e.message())?,
        }
        Ok(())
    }
}
