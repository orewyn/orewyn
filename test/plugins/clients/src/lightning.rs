//! The test plugin of `orewyn:world/lightning-strike`.

use orewyn::prelude::*;

/// Stops every channeled strike, the summoned ones west of x = 3, and every strike of a storm,
/// which would else put a bolt of its own among those that the tests count.
#[orewyn::plugin(id = "test:lightning-stop")]
#[derive(Default)]
pub(crate) struct LightningStop;

#[orewyn::handlers(id = "test:lightning-stop")]
impl LightningStop {
    #[orewyn::on("orewyn:world/lightning-strike")]
    fn strike(&mut self, _: &mut Ctx, ev: &LightningStrike) -> Decisions<LightningStrike> {
        match ev.cause {
            LightningCause::Channeling | LightningCause::Weather => Decisions::new().cancel(),
            LightningCause::Command if ev.position.x < 3 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }
}
