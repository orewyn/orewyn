//! The test plugin that saves the dying as a totem does.

use orewyn::prelude::*;

/// Keeps players and mobs alive with a little health and shows a golden apple as the
/// totem, or the totem of undying that a player holds in the off hand, except against
/// what bypasses invulnerability.
/// A decide handler tells nothing, so what a player held is told in the next tick.
#[orewyn::plugin(id = "test:death-save")]
#[derive(Default)]
pub(crate) struct Saver {
    held: Vec<(PlayerHandle, String)>,
}

#[orewyn::handlers(id = "test:death-save")]
impl Saver {
    #[orewyn::on("orewyn:player/death")]
    fn death(&mut self, _: &mut Ctx, e: &PlayerDeath) -> Decisions<PlayerDeath> {
        let held = format!("holds {:?} {:?}", e.main_hand, e.off_hand);
        self.held.push((e.player, held));
        if e.bypasses_invulnerability {
            return Decisions::new();
        }
        let totem = match e.off_hand.as_deref() {
            Some("minecraft:totem_of_undying") => "minecraft:totem_of_undying",
            _ => "minecraft:golden_apple",
        };
        Decisions::new().cancel().set_health(7.0).set_totem(totem)
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        for (player, held) in core::mem::take(&mut self.held) {
            let _ = ctx.tell(player, &held);
        }
    }

    #[orewyn::on("orewyn:world/entity-death")]
    fn mob_death(&mut self, _: &mut Ctx, e: &EntityDeath) -> Decisions<EntityDeath> {
        if e.bypasses_invulnerability {
            return Decisions::new();
        }
        Decisions::new()
            .cancel()
            .set_health(3.0)
            .set_totem("minecraft:golden_apple")
    }
}
