//! `allow-flight`: vanilla kicks a player who floats for more than four
//! seconds without being able to fly, also one who holds the vehicle that they steer there
//! ([riding](../../../docs/design/riding.md#floating)).

use crate::model::{Effect, GameMode, Message, Movement};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::Entity;
use crate::kernel::projectiles::mob_box;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

/// Ticks in the air before the kick, at normal gravity.
const ALLOWED: f64 = 80.0;
/// The gravity of a player and of a mob, in blocks a tick each tick.
pub(crate) const NORMAL_GRAVITY: f64 = 0.08;
/// Vanilla never sends away who floats with less gravity than this.
const NO_GRAVITY: f64 = 1.0e-5;
/// A move that falls by more than this is a fall, not a float.
const FALLS: f64 = -0.03125;
/// The width of a player.
const WIDTH: f64 = 0.6;
/// What vanilla looks around a body.
const MARGIN: f64 = 0.0625;
/// How far below the feet vanilla looks.
const BELOW: f64 = 0.55 + 0.0625;

/// How long a player has floated, alone or in the vehicle that they steer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Float {
    ticks: u32,
    allowed: f64,
    /// Whether it is their vehicle that floats.
    steered: bool,
}

/// A vehicle after a move of the client that steers it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steered {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub width: f64,
    pub height: f64,
    /// What pulls it down: 0 for one that flies or has no gravity.
    pub gravity: f64,
}

/// The ticks that what `gravity` pulls may float: longer the weaker the pull.
fn allowed(gravity: f64) -> Option<f64> {
    let ticks = ALLOWED * (NORMAL_GRAVITY / gravity).max(1.0);
    (gravity >= NO_GRAVITY).then(|| ticks.ceil())
}

/// Whether a player can stand on this mob, as on a block. Boats are apart.
fn is_solid(e: &Entity) -> bool {
    let name = e.kind.info().map(|k| k.name);
    name == Some("shulker") || (name == Some("happy_ghast") && !e.life.is_baby())
}

impl State {
    /// Notes whether a move leaves its player floating in the air, judged by the blocks and
    /// entities that the instance holds.
    pub(crate) fn note_floating(&mut self, player: EntityId, from: [f64; 3], m: &Movement) {
        let Some(to) = m.position else {
            return;
        };
        let floats = to[1] - from[1] >= FALLS && self.floats(player, to);
        self.keep_floating(player, floats.then_some(ALLOWED), false);
    }

    /// Notes whether a move leaves the vehicle that `player` steers floating. As in vanilla,
    /// the player's own right to fly does not count.
    pub(crate) fn note_vehicle_floating(&mut self, player: EntityId, v: &Steered) {
        let floats = v.to[1] - v.from[1] >= FALLS
            && !self.commands.access.live().world.allow_flight()
            && self.physics_of(player).is_some()
            && self.air_around(player, v.to, [v.width, v.height]);
        let allowed = allowed(v.gravity).filter(|_| floats);
        self.keep_floating(player, allowed, true);
    }

    /// Keeps the count of one who still floats, and drops that of one who does not.
    fn keep_floating(&mut self, player: EntityId, allowed: Option<f64>, steered: bool) {
        let Some(allowed) = allowed else {
            self.play.floating.remove(&player);
            return;
        };
        let new = Float {
            ticks: 0,
            allowed,
            steered,
        };
        let float = self.play.floating.entry(player).or_insert(new);
        float.allowed = allowed;
        float.steered = steered;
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
        let base = self.attribute_base(player, "scale", 1.0);
        let scale = self.attribute(player, "scale", base).total();
        let size = [WIDTH * scale, self.player_height(player) * scale];
        self.physics_of(player).is_some()
            && self.air_around(player, at, size)
            && !self.stands_on_entity(player, at, size[0])
    }

    /// Whether the top of a solid entity is just below the feet of a player at `at`.
    fn stands_on_entity(&mut self, player: EntityId, [x, y, z]: [f64; 3], width: f64) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let half = width / 2.0 + MARGIN;
        let area = Aabb {
            min: [x - half, y - BELOW, z - half].into(),
            max: [x + half, y + MARGIN, z + half].into(),
        };
        // An entity that moves up may be a little above where the client has it.
        let holds = |top: Aabb| top.intersects(&area) && top.max.y <= y + BELOW;
        self.boat_boxes(&world).any(|(_, b)| holds(b))
            || self.entities.all.near(&world, &area).iter().any(|id| {
                let solid = self.entities.all.get(id).filter(|e| is_solid(e));
                solid.and_then(mob_box).is_some_and(holds)
            })
    }

    /// Whether every block around and just below the body is loaded air.
    fn air_around(&self, player: EntityId, [x, y, z]: [f64; 3], [width, height]: [f64; 2]) -> bool {
        let Some(cells) = self.cells_of(player) else {
            return false;
        };
        let around = width / 2.0 + MARGIN;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let span = |low: f64, high: f64| (low.floor() as i32)..=(high.floor() as i32);
        let air = |pos: [i32; 3]| {
            let Some(state) = cells.chunks.state(pos) else {
                // Above and below the build height of a loaded chunk there is only air.
                let chunk = ChunkPos::of_block(pos[0], pos[2]);
                return cells.chunks.full_entry(chunk).is_some();
            };
            let name = cells.registry.block_name(state);
            name.is_some_and(|n| n.ends_with("air") && !n.ends_with("stairs"))
        };
        span(x - around, x + around).all(|bx| {
            span(y - BELOW, y + height + MARGIN)
                .all(|by| span(z - around, z + around).all(|bz| air([bx, by, bz])))
        })
    }

    /// Counts the ticks of those who float and sends away who did too long.
    pub(crate) fn tick_flight(&mut self) {
        let dead: Vec<EntityId> = self
            .play
            .floating
            .iter()
            .filter(|(p, float)| {
                self.deaths.is_dead(**p)
                    || self.rest.is_asleep(**p)
                    || !self.clients.contains_key(p)
                    // As vanilla, a rider floats only by the vehicle that they steer.
                    || if float.steered {
                        !self.ride_of(**p).is_some_and(|r| r.steering)
                    } else {
                        self.entities.riding.vehicle_of(**p).is_some()
                    }
            })
            .map(|(p, _)| *p)
            .collect();
        for player in dead {
            self.play.floating.remove(&player);
        }
        let mut long = Vec::new();
        for (player, float) in &mut self.play.floating {
            float.ticks += 1;
            if f64::from(float.ticks) > float.allowed {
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
