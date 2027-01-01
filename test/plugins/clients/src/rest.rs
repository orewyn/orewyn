//! The test plugins of `orewyn:player/wake` and `respawn-point`.

use orewyn::prelude::*;

/// Lets nobody keep a respawn point.
#[orewyn::plugin(id = "test:rest-stop")]
#[derive(Default)]
pub(crate) struct NoRest;

#[orewyn::handlers(id = "test:rest-stop")]
impl NoRest {
    #[orewyn::on("orewyn:player/respawn-point")]
    fn point(&mut self, _: &mut Ctx, _: &PlayerRespawnPoint) -> Decisions<PlayerRespawnPoint> {
        Decisions::new().cancel()
    }
}

/// Keeps sleepers in bed and says what it hears.
#[orewyn::plugin(id = "test:rest-keep")]
#[derive(Default)]
pub(crate) struct KeepInBed;

#[orewyn::handlers(id = "test:rest-keep")]
impl KeepInBed {
    #[orewyn::on("orewyn:player/wake")]
    fn wake(&mut self, _: &mut Ctx, _: &PlayerWake) -> Decisions<PlayerWake> {
        // The cancel of a wake that the player did not ask for does nothing.
        Decisions::new().cancel()
    }

    #[orewyn::react("orewyn:player/wake")]
    fn got_up(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerWake>) {
        let text = format!("wake {:?}", r.event.reason);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/respawn-point")]
    fn kept(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerRespawnPoint>) {
        let _ = ctx.tell(
            r.event.player,
            &format!("point {:?}", <[i32; 3]>::from(r.event.block)),
        );
    }
}
