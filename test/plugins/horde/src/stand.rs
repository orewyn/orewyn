//! Entities that stand still but for a few, and each call that reads what the last tick
//! published of them: the load of `cargo bench -p orewyn --bench load`.

use orewyn::prelude::String;
use orewyn::prelude::*;
use orewyn::rays::Ray;

/// Spawns of one tick, so that no tick hits a deadline.
const SPAWNS: u32 = 500;

#[derive(Default)]
pub struct Stand {
    world: String,
    count: u32,
    movers: u32,
    spawned: u32,
}

impl Stand {
    pub fn ask(&mut self, world: &str, count: i64, movers: i64) {
        self.world = String::from(world);
        self.count = u32::try_from(count).unwrap_or(0);
        self.movers = u32::try_from(movers).unwrap_or(0).min(self.count);
    }

    pub fn tick(&mut self, ctx: &mut Ctx) {
        if self.count == 0 {
            return;
        }
        let Ok(world) = ctx.world(&self.world) else {
            return;
        };
        let next = self.count.min(self.spawned + SPAWNS);
        for number in self.spawned..next {
            let _ = ctx.spawn_entity(world, number, "armor_stand", at(number, 0), [0.0, 0.0]);
        }
        let step = ctx.tick() % 2;
        for number in 0..self.movers.min(self.spawned) {
            let _ = ctx.teleport_entity(world, number, at(number, step), [0.0, 0.0]);
        }
        self.spawned = next;
        // What makes the host publish the boxes of rays and the values of entities.
        let _ = ctx.trace(
            world,
            &[Ray::new([0.0, 200.0, 0.0], [1.0, 200.0, 0.0]).and_entities()],
        );
        let _ = ctx.entity_data(
            world,
            orewyn::data::EntityName::Uuid(orewyn::Uuid::default()),
        );
    }
}

fn at(number: u32, step: u64) -> [f64; 3] {
    let y = if step == 0 { 64.0 } else { 65.0 };
    [
        f64::from(number % 200) * 2.0,
        y,
        f64::from(number / 200) * 2.0,
    ]
}
