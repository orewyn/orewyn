//! The test plugin of `orewyn:world/lightning-strike`.

use orewyn::prelude::*;

/// Stops every channeled strike, every strike of a storm, and the summoned ones
/// west of x = 3.
#[orewyn::plugin(id = "test:lightning-stop")]
#[derive(Default)]
pub(crate) struct LightningStop;

#[orewyn::handlers(id = "test:lightning-stop")]
impl LightningStop {
    #[orewyn::on("orewyn:world/lightning-strike")]
    fn strike(&mut self, _: &mut Ctx, ev: &LightningStrike) -> Decisions<LightningStrike> {
        match ev.cause {
            LightningCause::Weather | LightningCause::Channeling => Decisions::new().cancel(),
            LightningCause::Command if ev.position.x < 3 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }
}
