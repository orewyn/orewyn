//! The axolotl of `test:herd`. It stands, or floats in water, and swims or walks south while a
//! player holds a compass. While a player holds a feather it plays dead. One that has no variant
//! becomes blue, and two in love have a baby.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::{BUOYANCY, Drive};

use crate::floor;

#[derive(Debug)]
pub struct Axolotl;

impl MobMind for Axolotl {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().any(|p| p.held[0].as_deref() == item)
        };
        let [x, y, z] = senses.feet.into();
        let wet = world.water([floor(x), floor(y), floor(z)].into());
        let goes = held("minecraft:compass") && (wet || senses.on_ground);
        // In water it swims as fast as a fish, on land it walks.
        let pace = match (goes, wet) {
            (false, _) => 0.0,
            (true, true) => 0.7,
            (true, false) => 0.2,
        };
        let mut looks = MobLooks::default();
        if senses.variant.is_none() {
            looks = looks.name("variant", "blue");
        }
        if held("minecraft:feather") {
            looks = looks.flag("playing_dead", true);
        }
        let others = senses.peers.iter().filter(|p| p.id != senses.id);
        let mate = others
            .filter(|p| senses.in_love && p.in_love)
            .map(|p| p.id)
            .next();
        MobAction {
            drive: Drive {
                side: 0.0,
                ahead: pace,
                speed: pace,
                jump: false,
                floats: true,
                flight: wet.then_some(BUOYANCY),
            },
            looks,
            mate,
            ..MobAction::facing(0.0)
        }
    }
}
