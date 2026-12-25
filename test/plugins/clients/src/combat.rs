//! The test plugins of `orewyn:player/attack` and `orewyn:player/damage`.

use orewyn::prelude::*;

/// Lets nobody attack or use an entity.
#[orewyn::plugin(id = "test:pacifist")]
#[derive(Default)]
pub(crate) struct Pacifist;

#[orewyn::handlers(id = "test:pacifist")]
impl Pacifist {
    #[orewyn::on("orewyn:player/attack")]
    fn attack(&mut self, _: &mut Ctx, _: &PlayerAttack) -> Decisions<PlayerAttack> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/interact-entity")]
    fn interact(
        &mut self,
        _: &mut Ctx,
        _: &PlayerInteractEntity,
    ) -> Decisions<PlayerInteractEntity> {
        Decisions::new().cancel()
    }
}

/// Makes every hit five times as hard, and lets no operator take damage.
#[orewyn::plugin(id = "test:sturdy")]
#[derive(Default)]
pub(crate) struct Sturdy;

#[orewyn::handlers(id = "test:sturdy")]
impl Sturdy {
    #[orewyn::on("orewyn:player/damage")]
    fn damage(&mut self, ctx: &mut Ctx, e: &PlayerDamage) -> Decisions<PlayerDamage> {
        if ctx.operator_level(e.player).is_ok_and(|level| level > 0) {
            return Decisions::new().cancel();
        }
        Decisions::new().modify_damage(Modifier::Times(5.0))
    }
}
