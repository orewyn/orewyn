//! The phantom spawner: every minute or two, phantoms appear over players who have not slept for
//! three days, placed as vanilla does.
//!
//! `ponytail:` the phantoms hover where they appear until a plugin of mobs drives them. Upgrade
//! path: a provider of vanilla mobs that circles and swoops.

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::{SPAWN_MOBS, SPAWN_MONSTERS, SPAWN_PHANTOMS};
use orewyn_shared::world::spawning::NewMob;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{ChunkPos, weather::effective_difficulty};

use crate::model::GameMode;
use crate::model::statistics::StatType;

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Ticks without sleep before phantoms may come: three days.
const RESTLESS: i32 = 72_000;
/// How dim the sky must be.
const DARK: u8 = 5;
const SEA_LEVEL: f64 = 63.0;
const SALT: u64 = 0x0070_6861_6e74_6f6d;

impl State {
    pub(super) fn spawn_phantoms(&mut self) {
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            // A world whose mobs no plugin runs gets none by itself.
            let chunks = self.chunks.get(&world);
            if chunks.is_none_or(|c| c.providers.mobs.is_none()) {
                continue;
            }
            let mut random = TickRandom::new(&[SALT, self.tick]);
            let tick = self.tick;
            let next = self.rest.phantoms.get(&world).copied();
            if next.is_some_and(|at| tick < at) {
                continue;
            }
            let wait = u64::from(1200 + random.next_below(1200));
            self.rest.phantoms.insert(world.clone(), tick + wait);
            let dark = self
                .chunks
                .get(&world)
                .is_some_and(|c| c.dimension().sky_light && c.sky_darken() >= DARK);
            let rules = self.rules_of(&world);
            let allowed = [SPAWN_MOBS, SPAWN_MONSTERS, SPAWN_PHANTOMS]
                .into_iter()
                .all(|rule| rules.bool(rule));
            if next.is_none() || !dark || !allowed {
                continue;
            }
            let players: Vec<EntityId> = self
                .members
                .iter()
                .filter(|(_, w)| **w == world)
                .map(|(&p, _)| p)
                .collect();
            // Vanilla's number of the difficulty, 0 on peaceful.
            let difficulty = self.difficulty_of(&world);
            let hardness = difficulty as u32;
            for player in players {
                self.haunt(player, &world, hardness, &mut random);
            }
        }
    }

    fn haunt(&mut self, player: EntityId, world: &str, hardness: u32, random: &mut TickRandom) {
        if self.game_mode(player) == GameMode::Spectator || self.deaths.is_dead(player) {
            return;
        }
        let Some([x, y, z]) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
        let [bx, by, bz] = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
        let open = self
            .chunks
            .get(world)
            .and_then(|c| c.height(bx, bz))
            .is_some_and(|top| top <= by);
        let rested = self.statistics.get(&player).map_or(0, |s| {
            s.lock().get(StatType::Custom, "minecraft:time_since_rest")
        });
        let day = self.worlds.day_time(world);
        let inhabited = self
            .chunks
            .get(world)
            .map_or(0, |c| c.inhabited_time(ChunkPos::of_block(bx, bz)));
        let local = effective_difficulty(u8::try_from(hardness).unwrap_or(0), day, inhabited);
        if y < SEA_LEVEL || !open || !comes(rested, local, random) {
            return;
        }
        let mut offset = |bound: u32, from: f64| f64::from(random.next_below(bound)) + from;
        let position = [
            x + offset(21, -10.0),
            y + offset(15, 20.0),
            z + offset(21, -10.0),
        ];
        let Some(seed) = self.chunks.get(world).map(|c| c.seed().cast_unsigned()) else {
            return;
        };
        for _ in 0..=random.next_below(hardness + 1) {
            let mob = NewMob {
                kind: "phantom".to_owned(),
                position: position.into(),
                yaw: 0.0,
                width: 0.9,
                height: 0.5,
                rule: None,
                looks: None,
            };
            // As a mob of the spawn cycle, so that it goes when no player is near.
            self.add_natural(world, seed, &mob, None);
        }
    }
}

/// Vanilla asks for a difficulty harder than a draw of 0 to 3, then for a draw below the
/// ticks without rest to reach three days.
fn comes(rested: i32, local: f32, random: &mut TickRandom) -> bool {
    #[expect(clippy::cast_precision_loss, reason = "a draw below 3000 is exact")]
    let hard = (random.next_below(3000) as f32) < local * 1000.0;
    let drawn = random.next_below(u32::try_from(rested.max(1)).unwrap_or(1));
    hard && drawn >= RESTLESS.unsigned_abs()
}

#[cfg(test)]
mod tests;
