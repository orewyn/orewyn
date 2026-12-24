//! The test plugins of `orewyn:player/attack` and `orewyn:player/damage`.

use orewyn::prelude::*;

/// Lets nobody attack.
#[orewyn::plugin(id = "test:pacifist")]
#[derive(Default)]
pub(crate) struct Pacifist;

#[orewyn::handlers(id = "test:pacifist")]
impl Pacifist {
    #[orewyn::on("orewyn:player/attack")]
    fn attack(&mut self, _: &mut Ctx, _: &PlayerAttack) -> Decisions<PlayerAttack> {
        Decisions::new().cancel()
    }
}

/// Makes every hit five times as hard.
#[orewyn::plugin(id = "test:sturdy")]
#[derive(Default)]
pub(crate) struct Sturdy;

#[orewyn::handlers(id = "test:sturdy")]
impl Sturdy {
    #[orewyn::on("orewyn:player/damage")]
    fn damage(&mut self, _: &mut Ctx, _: &PlayerDamage) -> Decisions<PlayerDamage> {
        Decisions::new().modify_damage(Modifier::Times(5.0))
    }
}
