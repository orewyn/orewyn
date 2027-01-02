//! How an empty boat floats, falls and slides. The order of the operations is vanilla's, so that
//! the floating-point results are the same.

use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::chunks::{Near, WorldChunks};

pub(super) const GRAVITY: f64 = 0.04;
/// The motion that the physics did not allow, which counts as a collision.
const BLOCKED: f64 = 1.0e-5;

/// What a boat is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Status {
    InWater,
    UnderWater,
    UnderFlowingWater,
    OnLand,
    #[default]
    InAir,
}

/// What the last tick found around the boat.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Water {
    pub(super) status: Status,
    before: Status,
    level: f64,
    friction: f32,
    /// The fall speed of the last move.
    fall: f64,
}

impl Boat {
    pub(super) fn is_under_water(&self) -> bool {
        matches!(
            self.water.status,
            Status::UnderWater | Status::UnderFlowingWater
        )
    }
}

/// The blocks around one boat.
pub(crate) struct Sea<'a> {
    pub(crate) chunks: &'a WorldChunks,
    pub(crate) physics: &'a dyn Physics,
    near: Near<'a>,
}

impl<'a> Sea<'a> {
    pub(crate) fn new(chunks: &'a WorldChunks, physics: &'a dyn Physics) -> Self {
        let near = chunks.near();
        Self {
            chunks,
            physics,
            near,
        }
    }
}

impl BlockReader for Sea<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.near.block(x, y, z)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(super) fn floor(v: f64) -> i32 {
    v.floor() as i32
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(super) fn ceil(v: f64) -> i32 {
    v.ceil() as i32
}

impl Sea<'_> {
    /// The water cells of the layers `low..high` across the box, with the height of each
    /// surface and whether it is a source.
    fn water(&self, body: Aabb, low: i32, high: i32) -> impl Iterator<Item = (f64, bool)> {
        let xs = floor(body.min.x)..ceil(body.max.x);
        xs.flat_map(move |x| {
            (low..high).flat_map(move |y| {
                (floor(body.min.z)..ceil(body.max.z)).filter_map(move |z| {
                    let (height, source) = self.physics.water_height(self, [x, y, z].into())?;
                    Some((f64::from(y) + height, source))
                })
            })
        })
    }

    /// Looks what the boat is in now.
    pub(super) fn feel(&self, boat: &mut Boat) {
        let body = Aabb::of_entity(boat.position.into(), WIDTH, HEIGHT);
        boat.water.before = boat.water.status;
        let top = body.max.y + 0.001;
        let over: Vec<bool> = self
            .water(body, floor(body.max.y), ceil(top))
            .filter(|&(surface, _)| top < surface)
            .map(|(_, source)| source)
            .collect();
        if !over.is_empty() {
            boat.water.level = body.max.y;
            boat.water.status = if over.iter().all(|&source| source) {
                Status::UnderWater
            } else {
                Status::UnderFlowingWater
            };
            return;
        }
        let level = self
            .water(body, floor(body.min.y), ceil(body.min.y + 0.001))
            .map(|(surface, _)| surface)
            .fold(f64::MIN, f64::max);
        boat.water.level = level;
        if body.min.y < level {
            boat.water.status = Status::InWater;
            return;
        }
        let friction = self.friction(body);
        boat.water.status = if friction > 0.0 {
            boat.water.friction = friction;
            Status::OnLand
        } else {
            Status::InAir
        };
    }

    /// The surface of the water above a boat that just fell in.
    fn surface_above(&self, boat: &Boat) -> f64 {
        let body = Aabb::of_entity(boat.position.into(), WIDTH, HEIGHT);
        let (low, high) = (floor(body.max.y), ceil(body.max.y - boat.water.fall));
        for y in low..high {
            let surface = self
                .water(body, y, y + 1)
                .map(|(surface, _)| surface - f64::from(y))
                .fold(0.0, f64::max);
            if surface < 1.0 {
                return f64::from(y) + surface;
            }
        }
        f64::from(high) + 1.0
    }

    /// One tick of the speed of an empty boat.
    fn buoy(&self, boat: &mut Boat) {
        let water = boat.water;
        let fell_in = water.before == Status::InAir
            && !matches!(water.status, Status::InAir | Status::OnLand);
        if fell_in {
            boat.water.level = boat.position[1] + HEIGHT;
            let target = self.surface_above(boat) - HEIGHT + 0.101;
            let [x, _, z] = boat.position;
            if self
                .physics
                .is_free(self, Aabb::of_entity([x, target, z].into(), WIDTH, HEIGHT))
            {
                boat.position[1] = target;
                boat.velocity[1] = 0.0;
                boat.water.fall = 0.0;
            }
            boat.water.status = Status::InWater;
            return;
        }
        // As vanilla, the lift of the water stays without gravity, and so does the sinking
        // in flowing water.
        let (mut fall, mut lift) = (-boat.gravity.of(GRAVITY), 0.0);
        let keep;
        match water.status {
            Status::InWater => {
                lift = (water.level - boat.position[1]) / HEIGHT;
                keep = 0.9;
            }
            Status::UnderFlowingWater => {
                fall = -7.0e-4;
                keep = 0.9;
            }
            Status::UnderWater => {
                lift = f64::from(0.01_f32);
                keep = 0.45;
            }
            Status::InAir => keep = 0.9,
            Status::OnLand => keep = water.friction,
        }
        let keep = f64::from(keep);
        let [x, y, z] = boat.velocity;
        boat.velocity = [x * keep, y + fall, z * keep];
        if lift > 0.0 {
            boat.velocity[1] = (boat.velocity[1] + lift * (GRAVITY / 0.65)) * 0.75;
        }
    }

    /// One tick of an empty boat: it floats, then moves as far as the blocks allow.
    pub(super) fn drift(&self, boat: &mut Boat) {
        self.buoy(boat);
        boat.water.fall = boat.velocity[1];
        let body = Aabb::of_entity(boat.position.into(), WIDTH, HEIGHT);
        let moved = self
            .physics
            .collide(self, body, boat.velocity.into(), 0.0, boat.on_ground);
        let mut below = false;
        let axes = boat.position.iter_mut().zip(&mut boat.velocity);
        let axes = axes.zip(<[f64; 3]>::from(moved));
        for (axis, ((position, velocity), got)) in axes.enumerate() {
            *position += got;
            if (*velocity - got).abs() >= BLOCKED {
                below |= axis == 1 && *velocity < 0.0;
                *velocity = 0.0;
            }
        }
        boat.on_ground = below;
    }
}
