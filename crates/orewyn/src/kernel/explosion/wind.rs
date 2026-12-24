//! A wind burst: the push of an explosion without its harm.

use orewyn_shared::world::physics::Aabb;

use super::Blast;
use super::entities::{PLAYER, impact};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, PlayerCommand, SoundCategory};

impl State {
    /// A wind burst at `center`: it pushes as an explosion of `radius` does, times
    /// `multiplier`, and hurts nobody and no block.
    pub(crate) fn wind_burst(
        &mut self,
        world: &str,
        center: [f64; 3],
        radius: f32,
        multiplier: f64,
    ) {
        let blast = Blast {
            center,
            radius,
            decay: false,
            owner: None,
            respawn_point: false,
            spares_rails: false,
        };
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref() else {
            return;
        };
        let pushed: Vec<(EntityId, [f64; 3])> = self
            .members
            .iter()
            .filter(|(_, w)| *w == world)
            .filter_map(|(&player, _)| {
                let feet = self.parts.positions.get(&player)?.block();
                let body = Aabb::of_entity(feet, PLAYER.0, PLAYER.1);
                let hit = impact(blast, chunks, physics.as_ref(), feet, PLAYER.2, body)?;
                Some((player, hit.push.map(|v| v * multiplier)))
            })
            .collect();
        for (player, push) in pushed {
            let push = CombatCommand::Impulse(push);
            self.send_command(player, PlayerCommand::Combat(push));
        }
        let sound = "entity.wind_charge.wind_burst";
        self.sound_near(world, center, sound, SoundCategory::Block, (1.0, 1.0));
    }
}
