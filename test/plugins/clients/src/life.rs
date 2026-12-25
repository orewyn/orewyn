//! The test plugins of `orewyn:player/death` and `respawn`.

use orewyn::prelude::*;

/// Lets nobody die.
#[orewyn::plugin(id = "test:death-stop")]
#[derive(Default)]
pub(crate) struct NoDeath;

#[orewyn::handlers(id = "test:death-stop")]
impl NoDeath {
    #[orewyn::on("orewyn:player/death")]
    fn death(&mut self, _: &mut Ctx, _: &PlayerDeath) -> Decisions<PlayerDeath> {
        Decisions::new().cancel()
    }
}

/// Lets the dead keep what they carry, and tells them what killed them.
#[orewyn::plugin(id = "test:death-keep")]
#[derive(Default)]
pub(crate) struct KeepAtDeath;

#[orewyn::handlers(id = "test:death-keep")]
impl KeepAtDeath {
    #[orewyn::on("orewyn:player/death")]
    fn death(&mut self, _: &mut Ctx, _: &PlayerDeath) -> Decisions<PlayerDeath> {
        Decisions::new().set_keep_inventory(true)
    }

    #[orewyn::react("orewyn:player/death")]
    fn died(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDeath>) {
        let text = format!(
            "died of {}, by another: {}",
            r.event.kind,
            r.event.killer.is_some()
        );
        let _ = ctx.tell(r.event.player, &text);
    }
}

/// Refuses each player's first respawn.
#[orewyn::plugin(id = "test:respawn-stop")]
#[derive(Default)]
pub(crate) struct NotYet {
    asked: bool,
}

#[orewyn::handlers(id = "test:respawn-stop")]
impl NotYet {
    #[orewyn::on("orewyn:player/respawn")]
    fn respawn(&mut self, _: &mut Ctx, _: &PlayerRespawn) -> Decisions<PlayerRespawn> {
        if core::mem::replace(&mut self.asked, true) {
            Decisions::new()
        } else {
            Decisions::new().cancel()
        }
    }
}

/// Brings the dead back in the End.
#[orewyn::plugin(id = "test:respawn-send")]
#[derive(Default)]
pub(crate) struct ToTheEnd;

#[orewyn::handlers(id = "test:respawn-send")]
impl ToTheEnd {
    #[orewyn::on("orewyn:player/respawn")]
    fn respawn(&mut self, _: &mut Ctx, _: &PlayerRespawn) -> Decisions<PlayerRespawn> {
        Decisions::new().set_respawn_world("orewyn:end")
    }

    #[orewyn::react("orewyn:player/respawn")]
    fn back(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerRespawn>) {
        let _ = ctx.tell(r.event.player, &format!("asked for {}", r.event.to));
    }
}
