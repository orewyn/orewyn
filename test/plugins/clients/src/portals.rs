//! The test plugins of `orewyn:player/portal`.

use orewyn::prelude::*;

/// Keeps every player where they are.
#[orewyn::plugin(id = "test:portal-stop")]
#[derive(Default)]
pub(crate) struct Stop;

#[orewyn::handlers(id = "test:portal-stop")]
impl Stop {
    #[orewyn::on("orewyn:player/portal")]
    fn portal(&mut self, _: &mut Ctx, _: &PlayerPortal) -> Decisions<PlayerPortal> {
        Decisions::new().cancel()
    }
}

/// Sends a Nether portal to the End, and an end portal to the Nether. A traveller in the
/// block at x = 2 is sent to a world that does not exist, so does not travel.
#[orewyn::plugin(id = "test:portal-send")]
#[derive(Default)]
pub(crate) struct Send;

#[orewyn::handlers(id = "test:portal-send")]
impl Send {
    #[orewyn::on("orewyn:player/portal")]
    fn portal(&mut self, _: &mut Ctx, ev: &PlayerPortal) -> Decisions<PlayerPortal> {
        let to = match (ev.portal, ev.block) {
            (_, BlockPos { x: 2, .. }) => "orewyn:nowhere",
            (PortalKind::Nether, _) => "orewyn:end",
            (PortalKind::End, _) => "orewyn:nether",
            _ => return Decisions::new(),
        };
        Decisions::new().set_target(to)
    }

    #[orewyn::react("orewyn:player/portal")]
    fn travelled(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPortal>) {
        let to = match r.values("to") {
            [Value::Str(to)] => to,
            _ => &r.event.to,
        };
        let text = format!("{:?} portal to {to}", r.event.portal);
        let _ = ctx.tell(r.event.player, &text);
    }
}

/// Tells a traveller where its travel settled on, and decides nothing.
#[orewyn::plugin(id = "test:portal-watch")]
#[derive(Default)]
pub(crate) struct Watch;

#[orewyn::handlers(id = "test:portal-watch")]
impl Watch {
    #[orewyn::react("orewyn:player/portal")]
    fn travelled(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPortal>) {
        let text = format!("{:?} portal would lead to {}", r.event.portal, r.event.to);
        let _ = ctx.tell(r.event.player, &text);
    }
}
