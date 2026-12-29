//! Single particles that the players near them see.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;
use crate::model::particles::ParticleStyle;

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
        burst: ([f32; 3], f32),
        count: u32,
    ) {
        let style = ParticleStyle::plain(name);
        self.styled_particles_near(world, &style, position, burst, count);
    }

    /// As [`particles_near`](Self::particles_near), for a particle with options.
    pub(crate) fn styled_particles_near(
        &mut self,
        world: &str,
        style: &ParticleStyle,
        position: [f64; 3],
        (spread, speed): ([f32; 3], f32),
        count: u32,
    ) {
        for player in self.players_near(None, world, position, SEEN) {
            let command = PlayerCommand::Particle {
                style: style.clone(),
                position,
                spread,
                speed,
                count,
            };
            self.send_command(player, command);
        }
    }
}
