//! Which bodies touch, how hard each pair pushes, and how many crowd each body, as
//! `LivingEntity.pushEntities` and `Entity.push` of vanilla 26.4.1.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::store::EntityId;

/// The speed that one body gives another in a tick.
const FORCE: f64 = 0.05;
/// Bodies nearer than this along both axes have no direction to part in.
const TOUCHING: f64 = 0.01;
/// The edge of a cell of the lookup, in blocks.
const CELL: f64 = 2.0;

/// A body that pushes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Body {
    pub id: EntityId,
    pub position: [f64; 3],
    pub bounds: Aabb,
    /// Others are pushed off it and count it: it is not on something that it climbs.
    pub solid: bool,
    /// The kernel moves it: a client moves its own player.
    pub moves: bool,
    /// Something rides it, so no push moves it.
    pub carries: bool,
    /// What it rides.
    pub vehicle: Option<EntityId>,
}

/// What a tick of pushing does to one body.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Shove {
    /// The speed it gains along x and z.
    pub push: [f64; 2],
    /// The others that crowd it and ride nothing.
    pub crowd: usize,
}

/// What each body of one world undergoes, in the order of `bodies`. Each body pushes every
/// solid one that it overlaps, so two solid ones are pushed twice a tick. The cost grows
/// with the bodies and those each of them touches.
pub(super) fn shove(bodies: &[Body]) -> Vec<Shove> {
    let cells = lookup(bodies);
    let mut shoves: Vec<Shove> = vec![Shove::default(); bodies.len()];
    let mut near: Vec<usize> = Vec::new();
    for (a, one) in bodies.iter().enumerate() {
        near.clear();
        for cell in covered(&one.bounds) {
            let from = cells.partition_point(|&(at, _)| at < cell);
            let here = cells[from..].iter().take_while(|&&(at, _)| at == cell);
            near.extend(here.map(|&(_, body)| body));
        }
        near.sort_unstable();
        near.dedup();
        for &b in &near {
            let other: &Body = &bodies[b];
            if a == b || !other.solid || !one.bounds.intersects(&other.bounds) {
                continue;
            }
            shoves[a].crowd += usize::from(other.vehicle.is_none());
            let Some([x, z]) = between(one, other) else {
                continue;
            };
            if one.solid && one.moves && !one.carries {
                shoves[a].push[0] += x;
                shoves[a].push[1] += z;
            }
            if other.moves && !other.carries {
                shoves[b].push[0] -= x;
                shoves[b].push[1] -= z;
            }
        }
    }
    shoves
}

/// The push of `other` on `one`, and the other way round with the sign turned.
fn between(one: &Body, other: &Body) -> Option<[f64; 2]> {
    let rides_with = |a: &Body, b: &Body| a.vehicle.is_some_and(|v| v == b.id);
    let same = one.vehicle.is_some() && one.vehicle == other.vehicle;
    if same || rides_with(one, other) || rides_with(other, one) {
        return None;
    }
    let x = one.position[0] - other.position[0];
    let z = one.position[2] - other.position[2];
    let far = x.abs().max(z.abs());
    if far < TOUCHING {
        return None;
    }
    // Vanilla takes the root of the larger axis, not the length.
    let root = far.sqrt();
    let scale = (1.0 / root).min(1.0) * FORCE / root;
    Some([x * scale, z * scale])
}

/// Each cell that a body covers, with the body, in the order of the cells. One list, not a
/// list for each cell, so that a tick allocates once.
fn lookup(bodies: &[Body]) -> Vec<([i64; 3], usize)> {
    let mut cells = Vec::with_capacity(bodies.len() * 2);
    for (i, body) in bodies.iter().enumerate() {
        cells.extend(covered(&body.bounds).map(|cell| (cell, i)));
    }
    cells.sort_unstable();
    cells
}

/// The cells that a box covers.
///
/// `ponytail:` their number grows with the volume of the box, which only a slime far
/// larger than the game spawns makes matter. Upgrade path: compare such a body with all.
fn covered(bounds: &Aabb) -> impl Iterator<Item = [i64; 3]> + use<> {
    #[expect(clippy::cast_possible_truncation, reason = "a cell of a world")]
    let cell = |v: f64| (v / CELL).floor() as i64;
    let [min, max] = [bounds.min, bounds.max].map(|v| <[f64; 3]>::from(v).map(cell));
    (min[0]..=max[0]).flat_map(move |x| {
        (min[1]..=max[1]).flat_map(move |y| (min[2]..=max[2]).map(move |z| [x, y, z]))
    })
}

#[cfg(test)]
mod tests;
