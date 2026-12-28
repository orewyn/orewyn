//! The parrot of `test:herd`. While a player holds a compass it flies by its drive: up to y 67,
//! then south. While a player holds a feather it flies a path to the west. Otherwise nothing
//! drives it.

use orewyn::chunks::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use orewyn::paths::{PathMode, PathQuery};
use orewyn::chunks::physics::Drive;
use orewyn::mobs::Walk;

/// Vanilla's flying speed of a parrot.
const SPEED: f32 = 0.4;

#[derive(Debug, Default)]
pub struct Parrot {
    path: Option<Walk>,
}

impl MobMind for Parrot {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().any(|p| p.held[0].as_deref() == item)
        };
        let mut yaw = 0.0;
        let drive = if held("minecraft:compass") {
            let high = senses.feet[1] >= 67.0;
            let pace = if high { SPEED } else { 0.0 };
            Drive {
                ahead: pace,
                speed: SPEED,
                ..Drive::HOVER
            }
            .flying(if high { 0.0 } else { 1.0 })
        } else if held("minecraft:feather") {
            if self.path.is_none() {
                let goal = [-8, 68, 0];
                let query = PathQuery::new(0, PathMode::Fly, senses.feet, 0.5, 0.9, goal);
                self.path = world.find_path(&query).map(|found| Walk::new(&found));
            }
            let step = self.path.as_mut();
            match step.and_then(|path| path.fly(senses.feet, 0.5, SPEED)) {
                Some((towards, drive)) => {
                    yaw = towards;
                    drive
                }
                None => Drive::HOVER,
            }
        } else {
            Drive::default()
        };
        MobAction {
            drive,
            ..MobAction::facing(yaw)
        }
    }
}
