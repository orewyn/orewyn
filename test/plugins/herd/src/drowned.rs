//! The drowned of `test:herd`. It stands, or floats in water. While a player holds a compass it
//! goes south, swimming just under the surface of water and walking on land. While a player holds a stick it goes south
//! on whatever is below it, so in water it sinks and walks on the floor. While a player holds a
//! stick of bamboo it throws a trident at them.

use orewyn::chunks::mobs::{
    MobAction, MobAttack, MobMind, MobProjectile, MobSenses, MobShot, MobWorld,
};
use orewyn::chunks::physics::{BUOYANCY, Drive};

use crate::floor;

/// The ticks between two throws.
const BETWEEN: u32 = 30;

#[derive(Debug, Default)]
pub struct Drowned {
    wait: u32,
}

impl MobMind for Drowned {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let player = senses.players.first();
        let held = player.and_then(|p| p.held[0].as_deref());
        let [x, y, z] = senses.feet.into();
        let wet = world.water([floor(x), floor(y), floor(z)].into());
        let wades = held == Some("minecraft:stick");
        let goes = wades || held == Some("minecraft:compass");
        let swimming = wet && !wades;
        // Vanilla's drowned pushes itself 1.5 times as hard in water as its speed asks.
        let pace = match (goes, swimming) {
            (false, _) => 0.0,
            (true, true) => 0.345,
            (true, false) => 0.23,
        };
        self.wait = self.wait.saturating_sub(1);
        let at = player.filter(|_| held == Some("minecraft:bamboo") && self.wait == 0);
        let attack = at.map(|p| {
            self.wait = BETWEEN;
            let [x, _, z] = p.feet.into();
            MobAttack::Shoot(MobShot {
                projectile: MobProjectile::Trident,
                at: [x, p.eye_y - 0.3, z].into(),
                speed: 1.6,
                spread: 0.0,
                damage: 0.0,
                effects: alloc::vec::Vec::new(),
            })
        });
        // It swims with its eyes under water: it sinks while they would show.
        let under = world.water([floor(x), floor(y + 1.9), floor(z)].into());
        let lift = if under { BUOYANCY } else { 0.0 };
        MobAction {
            drive: Drive {
                side: 0.0,
                ahead: pace,
                speed: pace,
                jump: false,
                floats: false,
                flight: swimming.then_some(lift),
            },
            attack,
            ..MobAction::facing(0.0)
        }
    }
}
