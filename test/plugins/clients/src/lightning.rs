//! The test plugin of `orewyn:world/lightning-strike`.

use orewyn::prelude::*;

/// Stops every channeled strike and the summoned ones west of x = 3, and makes every
/// strike of a storm harmless.
#[orewyn::plugin(id = "test:lightning-stop")]
#[derive(Default)]
pub(crate) struct LightningStop;

#[orewyn::handlers(id = "test:lightning-stop")]
impl LightningStop {
    #[orewyn::on("orewyn:world/lightning-strike")]
    fn strike(&mut self, _: &mut Ctx, ev: &LightningStrike) -> Decisions<LightningStrike> {
        match ev.cause {
            LightningCause::Weather => Decisions::new().set_harmless(true),
            LightningCause::Channeling => Decisions::new().cancel(),
            LightningCause::Command if ev.position.x < 3 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }
}
