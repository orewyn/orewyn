//! `allow-flight`: vanilla kicks a player who floats for more than four
//! seconds without being able to fly.

use crate::model::{Effect, GameMode, Message, Movement};
use orewyn_shared::world::behaviour::BlockView;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

/// Ticks in the air before the kick, at normal gravity.
const ALLOWED: u32 = 80;
/// A move that falls by more than this is a fall, not a float.
const FALLS: f64 = -0.03125;
/// Half the width of a player, and what vanilla looks around it.
const AROUND: f64 = 0.3 + 0.0625;
/// How far below the feet vanilla looks.
const BELOW: f64 = 0.55 + 0.0625;

impl State {
    /// Notes whether a move leaves its player floating in the air.
    pub(crate) fn note_floating(&mut self, player: EntityId, from: [f64; 3], m: &Movement) {
        let Some(to) = m.position else {
            return;
        };
        if to[1] - from[1] >= FALLS && !m.on_ground && self.floats(player, to) {
            self.play.floating.entry(player).or_insert(0);
        } else {
            self.play.floating.remove(&player);
        }
    }

    /// Whether a player at `at` is where only flying keeps it.
    fn floats(&mut self, player: EntityId, at: [f64; 3]) -> bool {
        if self.commands.access.live().world.allow_flight() {
            return false;
        }
        let Some(row) = self.worlds.client_of(player) else {
            return false;
        };
        if row.mode == GameMode::Spectator || row.abilities.may_fly {
            return false;
        }
        if self.body(player).stance.gliding || self.living(player).has(Effect::Levitation) {
            return false;
        }
        self.physics_of(player).is_some() && self.air_around(player, at)
    }

    /// Whether every block around and just below the body is loaded air.
    fn air_around(&self, player: EntityId, [x, y, z]: [f64; 3]) -> bool {
        let Some(cells) = self.cells_of(player) else {
            return false;
        };
        let height = self.player_height(player);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let span = |low: f64, high: f64| (low.floor() as i32)..=(high.floor() as i32);
        let air = |pos| {
            let name = cells
                .chunks
                .state(pos)
                .and_then(|s| cells.registry.block_name(s));
            name.is_some_and(|n| n.ends_with("air") && !n.ends_with("stairs"))
        };
        span(x - AROUND, x + AROUND).all(|bx| {
            span(y - BELOW, y + height + 0.0625)
                .all(|by| span(z - AROUND, z + AROUND).all(|bz| air([bx, by, bz])))
        })
    }

    /// Counts the ticks of those who float and sends away who did too long.
    pub(crate) fn tick_flight(&mut self) {
        let dead: Vec<EntityId> = self
            .play
            .floating
            .keys()
            .copied()
            .filter(|p| {
                self.deaths.is_dead(*p) || self.rest.is_asleep(*p) || !self.clients.contains_key(p)
            })
            .collect();
        for player in dead {
            self.play.floating.remove(&player);
        }
        let mut long = Vec::new();
        for (player, ticks) in &mut self.play.floating {
            *ticks += 1;
            if *ticks > ALLOWED {
                long.push(*player);
            }
        }
        for player in long {
            self.play.floating.remove(&player);
            let why = Message::key("multiplayer.disconnect.flying");
            self.apply_client(player, ClientOp::Disconnect(why));
        }
    }
}
