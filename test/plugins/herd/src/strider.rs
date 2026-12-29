//! The strider of `test:herd`. While a player holds a compass it walks south, and while a
//! player holds a feather it shows that it is cold.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

#[derive(Debug)]
pub struct Strider;

impl MobMind for Strider {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().any(|p| p.held[0].as_deref() == item)
        };
        MobAction {
            drive: Drive {
                ahead: if held("minecraft:compass") { 0.25 } else { 0.0 },
                speed: 0.175,
                ..Drive::default()
            },
            looks: MobLooks::default().flag("cold", held("minecraft:feather")),
            ..MobAction::facing(0.0)
        }
    }
}
