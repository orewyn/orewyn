//! The phantom spawner: every minute or two, phantoms appear over players who have not slept
//! for three days, as vanilla's `PhantomSpawner` places them.
//!
//! `ponytail:` the phantoms hover where they appear, and every world is on normal. Upgrade
//! path: their flight with the mob AI, and the difficulty of issue 198.

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::SPAWN_PHANTOMS;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use crate::model::GameMode;
use crate::model::statistics::StatType;

use crate::kernel::entities::EntityOp;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Ticks without sleep before phantoms may come: three days.
const RESTLESS: i32 = 72_000;
/// The difficulty's number on normal.
const NORMAL: u32 = 2;
/// How dim the sky must be.
const DARK: u8 = 5;
const SEA_LEVEL: f64 = 63.0;
const SALT: u64 = 0x0070_6861_6e74_6f6d;

impl State {
    pub(super) fn spawn_phantoms(&mut self) {
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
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
            if next.is_none() || !dark || !self.rules_of(&world).bool(SPAWN_PHANTOMS) {
                continue;
            }
            let players: Vec<EntityId> = self
                .members
                .iter()
                .filter(|(_, w)| **w == world)
                .map(|(&p, _)| p)
                .collect();
            for player in players {
                self.haunt(player, &world, &mut random);
            }
        }
    }

    fn haunt(&mut self, player: EntityId, world: &str, random: &mut TickRandom) {
        if self.game_mode(player) == GameMode::Spectator || self.deaths.is_dead(player) {
            return;
        }
        let Some([x, y, z]) = self.parts.positions.get(&player).map(Position::block) else {
            return;
        };
        #[allow(clippy::cast_possible_truncation, reason = "a position is in range")]
        let [bx, by, bz] = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
        let open = self
            .chunks
            .get(world)
            .and_then(|c| c.height(bx, bz))
            .is_some_and(|top| top <= by);
        let rested = self
            .statistics
            .get(&player)
            .map_or(0, |s| s.get(StatType::Custom, "minecraft:time_since_rest"));
        if y < SEA_LEVEL || !open || !comes(rested, random) {
            return;
        }
        let mut offset = |bound: u32, from: f64| f64::from(random.next_below(bound)) + from;
        let position = [
            x + offset(21, -10.0),
            y + offset(15, 20.0),
            z + offset(21, -10.0),
        ];
        for _ in 0..=random.next_below(NORMAL + 1) {
            let uuid = Uuid::from_u64_pair(random.next_u64(), random.next_u64());
            self.apply_entity(EntityOp::Spawn {
                world: world.to_owned(),
                uuid,
                kind: "phantom".to_owned(),
                data: 0,
                position,
            });
        }
    }
}

/// Vanilla asks for a difficulty harder than a draw of 0 to 3, then for a draw below the
/// ticks without rest to reach three days.
fn comes(rested: i32, random: &mut TickRandom) -> bool {
    let hard = random.next_below(300) < NORMAL * 100;
    let drawn = random.next_below(u32::try_from(rested.max(1)).unwrap_or(1));
    hard && drawn >= RESTLESS.unsigned_abs()
}

#[cfg(test)]
mod tests;
