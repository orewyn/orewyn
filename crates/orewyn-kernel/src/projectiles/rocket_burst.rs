//! The burst of a rocket: what it shows, and whom its stars hurt.

use super::Shot;
use super::rocket::Rocket;
use super::step::Blocks;
use crate::kernel::combat::{Cause, Source};
use crate::kernel::melee::Blow;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entity event of a burst.
const BURST: i8 = 17;
/// How far a burst hurts, and its damage with one star and for each further one.
const RANGE: f64 = 5.0;
const DAMAGE: (f32, f32) = (7.0, 2.0);

impl State {
    /// Shows the burst and hurts what is near it, the glider it is lit on in full.
    pub(super) fn burst_rocket(&mut self, id: EntityId, world: &str, shot: &Shot, rocket: Rocket) {
        self.tracking.status(world.to_owned(), id, BURST);
        self.remove_entity(id);
        if rocket.stars == 0 {
            return;
        }
        let extra = u8::try_from(rocket.stars - 1).unwrap_or(u8::MAX);
        let damage = DAMAGE.0 + DAMAGE.1 * f32::from(extra);
        let at = shot.flight.position;
        let body = shot.flight.body().shrunk(-RANGE);
        let carried = shot.owner.filter(|_| rocket.attached);
        let mut hurt: Vec<(EntityId, f32)> = carried.map(|o| (o, damage)).into_iter().collect();
        for &player in self.players.values() {
            let near = self.player_box(world, player);
            if Some(player) == carried || !near.is_some_and(|b| b.intersects(&body)) {
                continue;
            }
            let Some(there) = self.activity.positions.get(&player).map(Position::block) else {
                continue;
            };
            let squared: f64 = (0..3).map(|a| (there[a] - at[a]).powi(2)).sum();
            if squared > RANGE * RANGE || !self.sees(world, at, there, player) {
                continue;
            }
            let share = ((RANGE - squared.sqrt()) / RANGE).max(0.0).sqrt();
            hurt.push((player, damage * super::launch::narrow(share)));
        }
        let data = self.player_settings.combat.clone();
        let Some(kind) = data.and_then(|d| d.kind("fireworks")) else {
            return;
        };
        for (player, amount) in hurt {
            let source = Source {
                cause: shot.owner.map_or(Cause::Environment, |_| Cause::Player),
                position: Some(at),
                ..Source::environment(kind)
            };
            let mut blow = Blow::new(player, source, amount);
            blow.attacker = shot.owner;
            self.strike(blow);
        }
    }

    /// Whether nothing solid is between the burst and the feet or the middle of a player.
    fn sees(&self, world: &str, from: [f64; 3], feet: [f64; 3], player: EntityId) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let Some(physics) = chunks.providers.physics.as_ref() else {
            return false;
        };
        let half = self.player_height(player) / 2.0;
        [0.0, half].into_iter().any(|up| {
            let to = [feet[0], feet[1] + up, feet[2]];
            physics
                .clip(&Blocks(chunks), from.into(), to.into())
                .is_none()
        })
    }
}
