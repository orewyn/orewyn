//! Experience that leaves something as orbs.

use super::{Content, Loose, unit};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The values that vanilla splits experience into, largest first.
const ORBS: [u32; 11] = [2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3, 1];

impl State {
    /// Drops `points` of experience as orbs where the player stands.
    pub(crate) fn award_at_player(&mut self, player: EntityId, points: u32) {
        let world = self.members.get(&player).cloned();
        let at = self.activity.positions.get(&player).copied();
        if let (Some(world), Some(at)) = (world, at) {
            self.award_experience(&world, at.block(), points);
        }
    }

    /// Drops `points` of experience as orbs at `position`.
    pub(crate) fn award_experience(&mut self, world: &str, position: [f64; 3], points: u32) {
        self.award_experience_toward(world, position, [0.0; 3], points);
    }

    /// Drops the orbs off `position` the way of `direction`, as vanilla does. A zero `direction`
    /// scatters them where they are.
    pub(crate) fn award_experience_toward(
        &mut self,
        world: &str,
        position: [f64; 3],
        direction: [f64; 3],
        mut points: u32,
    ) {
        let length = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
        let unit_way = direction.map(|v| if length > 0.0 { v / length } else { 0.0 });
        // Half of an orb's size away from what it leaves.
        let start = [0, 1, 2].map(|i| position[i] + unit_way[i] * 0.25);
        while let Some(value) = ORBS.into_iter().find(|&v| v <= points) {
            points -= value;
            let mut random = self.drop_random(world);
            let mut velocity = [
                (unit(&mut random) * 0.2 - 0.1) * 2.0,
                unit(&mut random) * 0.4,
                (unit(&mut random) * 0.2 - 0.1) * 2.0,
            ];
            let against: f64 = velocity.iter().zip(unit_way).map(|(v, d)| v * d).sum();
            if against < 0.0 {
                velocity = velocity.map(|v| -v);
            }
            let loose = Loose {
                content: Content::Orb(value),
                age: 0,
                // Clients see the orb before it is taken.
                delay: 2,
                owner: None,
                health: super::HEALTH,
            };
            self.spawn_loose(world, start, velocity, loose);
        }
    }
}
