//! A llama whose mind gives it a strength of 2 and little health, so that one hit kills it.

use orewyn::chunks::mobs::{MobAction, MobAttributes, MobMind, MobSenses, MobWorld};

const OWN: MobAttributes = MobAttributes {
    speed: 0.2,
    jump: 0.5,
    health: 1.0,
    strength: 2,
};

#[derive(Debug)]
pub(crate) struct Pack;

impl MobMind for Pack {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        MobAction {
            attributes: senses.attributes.is_none().then_some(OWN),
            ..MobAction::facing(0.0)
        }
    }
}
