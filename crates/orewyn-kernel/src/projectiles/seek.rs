//! How the bullet of a shulker finds its way: along one axis for a while, round what is in
//! the way, and straight at its target once it is near.

use orewyn_shared::world::SavedBullet;
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use crate::kernel::chunks::WorldChunks;

/// The speed that it works up to, and how fast that grows.
const SPEED: f64 = 0.15;
const GROWS: f64 = 1.025;
/// The share of the way to its heading that the velocity goes each tick.
const EASES: f64 = 0.2;
/// The target is this near or nearer: the bullet goes straight at it.
const NEAR: f64 = 2.0;
/// In the order of vanilla's numbers of a direction, which `Dir` is saved as.
const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// What a bullet keeps about its way.
#[derive(Debug, Clone)]
pub(super) struct Seek {
    /// By UUID, so that it is found again after a reload.
    pub target: Uuid,
    /// The velocity that it works towards.
    heading: [f64; 3],
    /// The side that it goes to; `None` once it goes straight at its target.
    side: Option<Side>,
    /// The ticks until it picks a way anew.
    steps: u32,
}

const fn axis(side: Side) -> usize {
    match side {
        Side::West | Side::East => 0,
        Side::Down | Side::Up => 1,
        Side::North | Side::South => 2,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn block_of(point: [f64; 3]) -> Pos {
    point.map(|v| v.floor() as i32)
}

/// The block of the middle of `body`, with half of its height.
fn middle(body: &Aabb) -> (Pos, f64) {
    let half = (body.max.y - body.min.y) / 2.0;
    let x = f64::midpoint(body.min.x, body.max.x);
    let z = f64::midpoint(body.min.z, body.max.z);
    (block_of([x, body.min.y + half, z]), half)
}

/// A whole number under `n`, from a number from 0 to 1.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "from 0 to under `n`, which is small"
)]
fn below(random: f64, n: usize) -> usize {
    (random * n as f64) as usize
}

fn is_air(chunks: &WorldChunks, pos: Pos) -> bool {
    let registry = chunks.registry();
    let state = chunks.state(pos);
    state.zip(registry).is_some_and(|(s, r)| r.is_air(s))
}

impl Seek {
    pub(super) const fn new(target: Uuid) -> Self {
        Self {
            target,
            heading: [0.0; 3],
            side: None,
            steps: 0,
        }
    }

    /// What is saved of a bullet that has this way.
    pub(super) fn saved(&self) -> SavedBullet {
        let side = self.side.and_then(|s| SIDES.iter().position(|&o| o == s));
        SavedBullet {
            target: Some(self.target.into_bytes()),
            heading: self.heading.into(),
            side: side.and_then(|s| u8::try_from(s).ok()),
            steps: self.steps,
        }
    }

    /// The way of a saved bullet; `None` for one that has no target.
    pub(super) fn revive(saved: &SavedBullet) -> Option<Box<Self>> {
        let side = saved.side.and_then(|s| SIDES.get(usize::from(s)));
        Some(Box::new(Self {
            target: Uuid::from_bytes(saved.target?),
            heading: <[f64; 3]>::from(saved.heading).map(|v| v.clamp(-1.0, 1.0)),
            side: side.copied(),
            steps: saved.steps,
        }))
    }

    /// Speeds the heading up and eases `velocity` towards it.
    pub(super) fn steer(&mut self, velocity: &mut [f64; 3]) {
        self.heading = self.heading.map(|v| (v * GROWS).clamp(-1.0, 1.0));
        for (v, heading) in velocity.iter_mut().zip(self.heading) {
            *v += (heading - *v) * EASES;
        }
    }

    /// Turns when the time is up, a block stands ahead or it is level with its target on
    /// the axis that it goes.
    pub(super) fn after_move(
        &mut self,
        chunks: &WorldChunks,
        position: [f64; 3],
        body: &Aabb,
        random: &mut dyn FnMut() -> f64,
    ) {
        if self.steps > 0 {
            self.steps -= 1;
            if self.steps == 0 {
                self.turn(chunks, position, body, random);
            }
        }
        let Some(side) = self.side else {
            return;
        };
        let current = block_of(position);
        let ahead = chunks.state(side.from(current));
        let stands = ahead.is_some_and(|s| chunks.traits(s).is_some_and(|t| t.full_cube));
        let level = current.get(axis(side)) == middle(body).0.get(axis(side));
        if stands || level {
            self.turn(chunks, position, body, random);
        }
    }

    /// Picks the way anew, on another axis than the last one.
    pub(super) fn turn(
        &mut self,
        chunks: &WorldChunks,
        position: [f64; 3],
        body: &Aabb,
        random: &mut dyn FnMut() -> f64,
    ) {
        let avoid = self.side.map_or(1, axis);
        let (block, half) = middle(body);
        let centre = block.map(|v| f64::from(v) + 0.5);
        let far: f64 = (0..3).map(|a| (centre[a] - position[a]).powi(2)).sum();
        let mut to = [centre[0], f64::from(block[1]) + half, centre[2]];
        self.side = None;
        if far >= NEAR * NEAR {
            let side = pick(chunks, block_of(position), block, avoid, random);
            let step = side.from([0; 3]);
            to = [0, 1, 2].map(|a| position[a] + f64::from(step[a]));
            self.side = Some(side);
        }
        let way = [0, 1, 2].map(|a| to[a] - position[a]);
        let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        self.heading = if length > 0.0 {
            way.map(|v| v / length * SPEED)
        } else {
            [0.0; 3]
        };
        self.steps = u32::try_from(10 + below(random(), 5) * 10).unwrap_or(10);
    }
}

/// A side from `current` that is free and nearer to `goal`, else any free one.
fn pick(
    chunks: &WorldChunks,
    current: Pos,
    goal: Pos,
    avoid: usize,
    random: &mut dyn FnMut() -> f64,
) -> Side {
    let nearer: Vec<Side> = SIDES
        .into_iter()
        .filter(|&side| {
            let (a, to) = (axis(side), side.from(current));
            let gets = goal[a].abs_diff(to[a]) < goal[a].abs_diff(current[a]);
            a != avoid && gets && is_air(chunks, to)
        })
        .collect();
    if let Some(&side) = nearer.get(below(random(), nearer.len())) {
        return side;
    }
    let mut any = SIDES[below(random(), SIDES.len())];
    for _ in 0..5 {
        if is_air(chunks, any.from(current)) {
            break;
        }
        any = SIDES[below(random(), SIDES.len())];
    }
    any
}
