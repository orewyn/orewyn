//! The test plugins of `orewyn:player/sleep`, `wake` and `respawn-point`.

use orewyn::prelude::*;

/// Lets nobody lie down or keep a respawn point.
#[orewyn::plugin(id = "test:rest-stop")]
#[derive(Default)]
pub(crate) struct NoRest;

#[orewyn::handlers(id = "test:rest-stop")]
impl NoRest {
    #[orewyn::on("orewyn:player/sleep")]
    fn sleep(&mut self, _: &mut Ctx, _: &PlayerSleep) -> Decisions<PlayerSleep> {
        Decisions::new().cancel()
    }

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
    fn wake(&mut self, _: &mut Ctx, ev: &PlayerWake) -> Decisions<PlayerWake> {
        // The cancel of a wake that the player did not ask for does nothing.
        match ev.reason {
            WakeReason::Day => Decisions::new(),
            _ => Decisions::new().cancel(),
        }
    }

    #[orewyn::react("orewyn:player/wake")]
    fn got_up(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerWake>) {
        let text = format!("wake {:?}", r.event.reason);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/sleep")]
    fn lay_down(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSleep>) {
        let _ = ctx.tell(r.event.player, "lay down");
    }

    #[orewyn::react("orewyn:player/respawn-point")]
    fn kept(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerRespawnPoint>) {
        let _ = ctx.tell(
            r.event.player,
            &format!("point {:?}", <[i32; 3]>::from(r.event.block)),
        );
    }
}
