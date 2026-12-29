//! A spider or a cave spider: it runs south whatever is below or ahead of it.

use orewyn::chunks::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

#[derive(Debug)]
pub struct Climber;

impl MobMind for Climber {
    fn tick(&mut self, _senses: MobSenses<'_>, _world: &mut dyn MobWorld) -> MobAction {
        MobAction {
            drive: Drive {
                ahead: 0.3,
                speed: 0.3,
                ..Drive::default()
            },
            ..MobAction::facing(0.0)
        }
    }
}
