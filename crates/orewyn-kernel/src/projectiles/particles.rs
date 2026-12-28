//! Single particles that the players near them see.

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;

/// How far a particle is seen.
const SEEN: f64 = 32.0;

impl State {
    /// Shows particles to the players of the world of `player` who are near.
    pub(super) fn particles_by(
        &mut self,
        player: EntityId,
        name: &str,
        position: [f64; 3],
        burst: ([f32; 3], f32),
        count: u32,
    ) {
        if let Some(world) = self.members.get(&player).cloned() {
            self.particles_near(&world, name, position, burst, count);
        }
    }

    /// Shows particles to the players of `world` who are near `position`.
    pub(crate) fn particles_near(
        &mut self,
        world: &str,
        name: &str,
        position: [f64; 3],
        (spread, speed): ([f32; 3], f32),
        count: u32,
    ) {
        let near: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| {
                let there = self.members.get(p).is_some_and(|w| w == world);
                let at = self.activity.positions.get(p).map(Position::block);
                there
                    && at.is_some_and(|at| {
                        let far = at.iter().zip(position).map(|(a, b)| (a - b).powi(2));
                        far.sum::<f64>() < SEEN * SEEN
                    })
            })
            .collect();
        for player in near {
            let command = PlayerCommand::Particle {
                name: name.to_owned(),
                position,
                spread,
                speed,
                count,
            };
            self.send_command(player, command);
        }
    }
}
