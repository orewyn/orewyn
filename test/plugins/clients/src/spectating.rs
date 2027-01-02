//! The test plugin of the events of a spectator's view (issue #3736).

use orewyn::prelude::*;

/// Tells a spectator when its view begins and ends, and answers `viewing`.
#[orewyn::plugin(id = "test:spectating")]
#[derive(Default)]
pub(crate) struct Spectating;

#[orewyn::handlers(id = "test:spectating")]
impl Spectating {
    #[orewyn::react("orewyn:player/spectate-start")]
    fn started(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSpectateStart>) {
        let text = format!("view starts {}", r.event.target);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/spectate-end")]
    fn ended(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSpectateEnd>) {
        let e = &r.event;
        let text = format!("view ends {} {:?}", e.target, e.reason);
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::command("viewing <who:player>")]
    fn viewing(&mut self, ctx: &mut Ctx, _: &Command, who: PlayerHandle) -> Result<String, Error> {
        let target = ctx.spectating(who)?;
        Ok(target.map_or_else(
            || "viewing nothing".to_owned(),
            |uuid| format!("viewing {}", uuid),
        ))
    }
}
