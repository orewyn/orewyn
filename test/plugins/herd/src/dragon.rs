//! The mind of an ender dragon: it hovers where it is, and while a player holds a feather it
//! flies ahead and shows that it charges.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

#[derive(Debug)]
pub struct Dragon;

impl MobMind for Dragon {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let feather = Some("minecraft:feather");
        let flies = senses
            .players
            .iter()
            .any(|p| p.held[0].as_deref() == feather);
        let mut action = MobAction::facing(senses.yaw);
        action.drive = Drive::HOVER;
        if flies {
            // A dragon's head is behind its yaw, as in vanilla, so ahead is negative.
            action.drive.ahead = -1.0;
            action.looks = MobLooks::default().name("phase", "charging_player");
        }
        action
    }
}
