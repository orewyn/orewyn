//! What vanilla's `ServerEntity.sendChanges` decides, once for each entity:
//! whether this tick has an update, and what is in it ([`super::update`]).
//!
//! The decisions follow the bytecode of 26.4.1. The state is what watchers
//! were last told, which every later delta builds on.

use super::input::{Flags, Tracked};
use super::kind::KindInfo;
use super::update::{Sent, Update};
use orewyn_model::{Moved as Movement, pack_degrees};

/// Units of a relative move in one block.
const UNITS: f64 = 4096.0;
/// A squared move in blocks from which a position is worth sending.
const MIN_MOVE_SQUARED: f64 = 7.629_394_531_25e-6;
/// A squared change of velocity from which it is worth sending.
const MIN_VELOCITY_SQUARED: f64 = 1.0e-7;
/// Every so many ticks of an entity, its position goes out even if unchanged.
const FORCED_POSITION: u32 = 60;
/// Updates after which a full position is due.
const FULL_AFTER: u32 = 400;

/// The sync state of one entity.
#[derive(Debug, Clone, Copy)]
pub(super) struct SyncState {
    pub(super) sent: Sent,
    /// Vanilla's `tickCount`, which the interval is tested against.
    ticks: u32,
    full_delay: u32,
    on_ground: bool,
    was_riding: bool,
}

/// `Math.round(v * 4096)`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java rounds to a long; a world is far inside its range"
)]
fn encode(v: f64) -> i64 {
    (v * UNITS + 0.5).floor() as i64
}

/// Whether rounding to move units changes the value.
#[allow(
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "vanilla tests the loss against exactly zero"
)]
fn lossy(v: f64) -> bool {
    encode(v) as f64 / UNITS != v
}

/// The relative move, or `None` when it does not fit.
fn delta(from: [f64; 3], to: [f64; 3]) -> Option<[i16; 3]> {
    let axis = |i: usize| i16::try_from(encode(to[i]).saturating_sub(encode(from[i]))).ok();
    Some([axis(0)?, axis(1)?, axis(2)?])
}

/// Items at rest against a block need the exact position.
fn item_needs_full(input: &Tracked, delta: [i16; 3]) -> bool {
    let [x, _, z] = input.position;
    let (moved_x, moved_z) = (delta[0] != 0, delta[2] != 0);
    let vertical =
        input.flags.has(Flags::HIT_VERTICAL) && ((moved_x && lossy(x)) || (moved_z && lossy(z)));
    // Vanilla crosses the axes in this branch.
    let side = input.flags.has(Flags::HIT_SIDE) && ((moved_x && lossy(z)) || (moved_z && lossy(x)));
    vertical || side
}

fn length_squared(v: [f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

fn difference(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

impl SyncState {
    /// The state of an entity that has just appeared in the tracker.
    pub(super) fn new(input: &Tracked) -> Self {
        Self {
            sent: Sent {
                position: input.position,
                yaw: pack_degrees(input.yaw),
                pitch: pack_degrees(input.pitch),
                head_yaw: pack_degrees(input.head_yaw),
                velocity: input.velocity,
            },
            ticks: 0,
            full_delay: 0,
            on_ground: input.flags.has(Flags::ON_GROUND),
            was_riding: false,
        }
    }

    /// One tick of one entity.
    pub(super) fn step(&mut self, input: &Tracked, kind: &KindInfo) -> Update {
        let mut update = Update::default();
        if input.flags.has(Flags::SYNC_POSITION) {
            let next = |p: u32| (self.ticks / p).saturating_add(1).saturating_mul(p);
            self.ticks = match kind.interval {
                0 => 0,
                p => next(p),
            };
        }
        let due = kind.interval != 0 && self.ticks.is_multiple_of(kind.interval);
        let metadata = input.flags.has(Flags::METADATA);
        if due || metadata || input.flags.has(Flags::NEEDS_SYNC) {
            if input.flags.has(Flags::RIDING) {
                self.ride(input, &mut update);
            } else {
                self.travel(input, kind, &mut update);
            }
            let head = pack_degrees(input.head_yaw);
            if head != self.sent.head_yaw {
                self.sent.head_yaw = head;
                update.head_yaw = Some(head);
            }
            update.metadata = metadata;
        }
        self.ticks = self.ticks.wrapping_add(1);
        if input.flags.has(Flags::SYNC_VELOCITY) {
            update.velocity = Some(input.velocity);
        }
        update
    }

    /// A passenger: the vehicle moves it, so only the rotation goes out.
    fn ride(&mut self, input: &Tracked, update: &mut Update) {
        let rotation = [pack_degrees(input.yaw), pack_degrees(input.pitch)];
        if rotation != [self.sent.yaw, self.sent.pitch] {
            [self.sent.yaw, self.sent.pitch] = rotation;
            update.movement = Some(Movement::Rotate {
                rotation,
                on_ground: input.flags.has(Flags::ON_GROUND),
            });
        }
        self.sent.position = input.position;
        self.was_riding = true;
    }

    fn travel(&mut self, input: &Tracked, kind: &KindInfo, update: &mut Update) {
        self.full_delay = self.full_delay.saturating_add(1);
        if input.flags.has(Flags::NEEDS_SYNC) || kind.track_deltas {
            let change = length_squared(difference(input.velocity, self.sent.velocity));
            let stopped = change > 0.0 && length_squared(input.velocity) <= 0.0;
            if change > MIN_VELOCITY_SQUARED || stopped {
                self.sent.velocity = input.velocity;
                update.velocity = Some(input.velocity);
            }
        }
        update.movement = self.movement(input, kind);
        match update.movement {
            Some(Movement::Sync { .. }) => {
                self.sent.position = input.position;
                self.sent.yaw = pack_degrees(input.yaw);
                self.sent.pitch = pack_degrees(input.pitch);
                self.sent.head_yaw = pack_degrees(input.head_yaw);
            }
            Some(Movement::Delta { rotation, .. }) => {
                self.sent.position = input.position;
                if let Some([yaw, pitch]) = rotation {
                    [self.sent.yaw, self.sent.pitch] = [yaw, pitch];
                }
            }
            Some(Movement::Rotate { rotation, .. }) => {
                [self.sent.yaw, self.sent.pitch] = rotation;
            }
            None => {}
        }
        self.was_riding = false;
    }

    /// Vanilla's `createMovePacket`.
    fn movement(&mut self, input: &Tracked, kind: &KindInfo) -> Option<Movement> {
        let on_ground = input.flags.has(Flags::ON_GROUND);
        let full = Movement::Sync {
            position: input.position,
            velocity: input.velocity,
            yaw: input.yaw,
            pitch: input.pitch,
            on_ground,
        };
        if input.flags.has(Flags::PRECISE)
            || self.full_delay > FULL_AFTER
            || self.was_riding
            || self.on_ground != on_ground
        {
            self.on_ground = on_ground;
            self.full_delay = 0;
            return Some(full);
        }
        let rotation = [pack_degrees(input.yaw), pack_degrees(input.pitch)];
        // Arrows send both, changed or not.
        let arrow = matches!(kind.name, "arrow" | "spectral_arrow" | "trident");
        let turned = arrow || rotation != [self.sent.yaw, self.sent.pitch];
        let moved = length_squared(difference(input.position, self.sent.position));
        let send_position =
            arrow || moved >= MIN_MOVE_SQUARED || self.ticks.is_multiple_of(FORCED_POSITION);
        if !send_position {
            return turned.then_some(Movement::Rotate {
                rotation,
                on_ground,
            });
        }
        match delta(self.sent.position, input.position) {
            Some(d) if !(kind.name == "item" && item_needs_full(input, d)) => {
                Some(Movement::Delta {
                    delta: d,
                    rotation: turned.then_some(rotation),
                    on_ground,
                })
            }
            _ => Some(full),
        }
    }
}
