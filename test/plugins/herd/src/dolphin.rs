//! The dolphin of `test:herd`. It floats in water and lies on land, swims south while a player
//! holds a compass and leaps out of the water while a player holds a feather.

use orewyn::chunks::mobs::{Jet, MobAction, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

use crate::floor;

#[derive(Debug)]
pub struct Dolphin;

impl MobMind for Dolphin {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().any(|p| p.held[0].as_deref() == item)
        };
        let [x, y, z] = senses.feet.into();
        let wet = world.water([floor(x), floor(y), floor(z)].into());
        let pace = if wet && held("minecraft:compass") {
            0.7
        } else {
            0.0
        };
        let drive = if wet {
            Drive {
                ahead: pace,
                speed: pace,
                ..Drive::AFLOAT
            }
        } else {
            Drive::default()
        };
        let leaps = wet && held("minecraft:feather");
        MobAction {
            drive,
            jet: leaps.then_some(Jet::Push([0.0, 0.7, 0.0].into())),
            ..MobAction::facing(0.0)
        }
    }
}
