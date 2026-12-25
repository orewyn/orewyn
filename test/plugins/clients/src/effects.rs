//! The test plugins of `orewyn:player/effect-change`.

use orewyn::events::{EffectAction, Modifier};
use orewyn::prelude::*;

/// Gives no speed, and lets nobody lose an effect.
#[orewyn::plugin(id = "test:effects-stop")]
#[derive(Default)]
pub(crate) struct KeepEffects;

#[orewyn::handlers(id = "test:effects-stop")]
impl KeepEffects {
    #[orewyn::on("orewyn:player/effect-change")]
    fn changed(&mut self, _: &mut Ctx, e: &PlayerEffectChange) -> Decisions<PlayerEffectChange> {
        if e.action == EffectAction::Remove || e.effect == "speed" {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }
}

/// Gives every effect at level 3, for twice as long.
#[orewyn::plugin(id = "test:effects-change")]
#[derive(Default)]
pub(crate) struct ChangeEffects;

#[orewyn::handlers(id = "test:effects-change")]
impl ChangeEffects {
    #[orewyn::on("orewyn:player/effect-change")]
    fn changed(&mut self, _: &mut Ctx, _: &PlayerEffectChange) -> Decisions<PlayerEffectChange> {
        Decisions::new()
            .set_amplifier(2)
            .modify_duration(Modifier::Times(2.0))
    }
}

/// Says what it hears about effects, and lets it all happen.
#[orewyn::plugin(id = "test:effects-see")]
#[derive(Default)]
pub(crate) struct SeeEffects;

#[orewyn::handlers(id = "test:effects-see")]
impl SeeEffects {
    #[orewyn::react("orewyn:player/effect-change")]
    fn changed(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerEffectChange>) {
        let e = &r.event;
        let action = match e.action {
            EffectAction::Add => "add",
            EffectAction::Remove => "remove",
        };
        let text = format!(
            "effect {action} {} {} {}",
            e.effect, e.amplifier, e.duration
        );
        let _ = ctx.tell(e.player, &text);
    }
}
