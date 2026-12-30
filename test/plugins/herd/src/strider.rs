//! The strider of `test:herd`. While a player holds a compass it walks south, while a player
//! holds a feather it shows that it is cold, and while a player holds a map it follows a path
//! over lava to the south.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;
use orewyn::mobs::Walk;
use orewyn::paths::{PathMode, PathQuery};

/// Vanilla's movement speed of a strider.
const SPEED: f32 = 0.175;
/// The ticks for which a path is followed before it is found again: the blocks can change,
/// and `world` answers from the chunks as published, which can be a tick behind.
// ponytail: found again on a timer; find it when a block on it changes once that costs.
const KEPT_FOR: u32 = 20;

#[derive(Debug, Default)]
pub struct Strider {
    path: Option<Walk>,
    /// The ticks since the path was found.
    age: u32,
}

impl Strider {
    /// Follows a path to the far end of the lake, with vanilla's path costs of a strider.
    fn follow(&mut self, feet: [f64; 3], world: &mut dyn MobWorld) -> (f32, Drive) {
        self.age += 1;
        if self.path.is_none() || self.age >= KEPT_FOR {
            let mut query = PathQuery::new(0, PathMode::Walk, feet, 0.9, 1.7, [2, 62, 11]);
            query.can_walk_on_lava = true;
            query.follow_range = 32.0;
            let costs = [("water", -1.0), ("fire", 0.0), ("fire_in_neighbor", 0.0)];
            query.costs = costs.map(|(kind, cost)| (kind.into(), cost)).into();
            self.path = world.find_path(&query).map(|found| Walk::new(&found));
            self.age = 0;
        }
        let step = self.path.as_mut();
        step.and_then(|path| path.steer(feet, 0.9, SPEED))
            .unwrap_or_default()
    }
}

impl MobMind for Strider {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().any(|p| p.held[0].as_deref() == item)
        };
        let straight = Drive {
            ahead: if held("minecraft:compass") { 0.25 } else { 0.0 },
            speed: SPEED,
            ..Drive::default()
        };
        let (yaw, drive) = if held("minecraft:map") {
            self.follow(senses.feet.into(), world)
        } else {
            (0.0, straight)
        };
        MobAction {
            drive,
            looks: MobLooks::default().flag("cold", held("minecraft:feather")),
            ..MobAction::facing(yaw)
        }
    }
}
