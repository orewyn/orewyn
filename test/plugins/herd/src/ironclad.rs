//! The iron golem of `test:herd`, which stands where it is and shows what the item in the
//! player's hand says, once each time they take it: it swings at a stick, offers a poppy at
//! a poppy and puts it away at a feather. At a bone it is told to roar, which no golem does,
//! and plays a level event, so that the test knows when that was.

use orewyn::chunks::mobs::{MobAction, MobGesture, MobMind, MobSenses, MobWorld};

#[derive(Debug, Default)]
pub struct Ironclad {
    /// What the player held in the last tick.
    held: Option<MobGesture>,
}

impl MobMind for Ironclad {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let held = senses
            .players
            .iter()
            .find_map(|p| match p.held[0].as_deref()? {
                "minecraft:stick" => Some(MobGesture::Attack),
                "minecraft:poppy" => Some(MobGesture::OfferFlower),
                "minecraft:feather" => Some(MobGesture::TakeBackFlower),
                "minecraft:bone" => Some(MobGesture::Roar),
                _ => None,
            });
        let gesture = held.filter(|_| held != self.held);
        self.held = held;
        MobAction {
            gesture,
            level_event: (gesture == Some(MobGesture::Roar)).then_some(1025),
            ..MobAction::facing(senses.yaw)
        }
    }
}
