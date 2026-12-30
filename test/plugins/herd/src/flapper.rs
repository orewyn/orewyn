//! A bat, which also flies east as vanilla's does while a player holds a stick: it adds to the
//! velocity that it senses, and is heard taking off.

use orewyn::chunks::mobs::{Jet, MobAction, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

use crate::dresser::Dresser;

/// The level event of a bat that takes off.
const TAKEOFF: i32 = 1025;

#[derive(Debug)]
pub struct Flapper {
    dresser: Dresser,
    flies: bool,
}

impl Flapper {
    pub fn new(dresser: Dresser) -> Self {
        Self {
            dresser,
            flies: false,
        }
    }
}

impl MobMind for Flapper {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let stick = Some("minecraft:stick");
        if !senses.players.iter().any(|p| p.held[0].as_deref() == stick) {
            return self.dresser.tick(senses, world);
        }
        // The steps of vanilla's bat: it halves its climb, then steers towards its spot.
        let [x, y, z] = senses.velocity.into();
        let y = y * 0.6;
        let velocity = [x + (0.5 - x) * 0.1, y + (0.7 - y) * 0.1, z - z * 0.1];
        let mut action = MobAction::facing(-90.0);
        action.drive = Drive {
            ahead: 0.5,
            ..Drive::default()
        };
        action.jet = Some(Jet::Push(velocity.into()));
        action.level_event = (!self.flies).then_some(TAKEOFF);
        self.flies = true;
        action
    }
}
