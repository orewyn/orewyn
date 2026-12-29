//! A plugin's query as a request of the service, with the limits of what a plugin
//! may ask: one search must stay small, whatever the numbers in it.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::paths::{FoundPath, PathMode, PathQuery};

use super::{Mode, Mover, Path, PathRequest, PathType, PathWorld, Scratch, find_path};
use crate::kernel::EntityId;

/// The largest x and z, in blocks: the world border.
const BORDER: f64 = 30_000_000.0;
/// The largest y.
const HIGHEST: f64 = 4_096.0;
/// The largest width and height of a mob: a ghast's.
const MAX_SIZE: f32 = 4.0;
/// The longest follow range: a search visits at most 16 nodes for each block of it.
const MAX_RANGE: f32 = 64.0;
/// The deepest drop that is looked for.
const MAX_FALL: u32 = 32;
/// The most targets of one query.
const MAX_TARGETS: usize = 8;

fn inside([x, y, z]: [f64; 3]) -> bool {
    x.abs() <= BORDER && z.abs() <= BORDER && y.abs() <= HIGHEST
}

fn check(q: &PathQuery) -> Result<(), &'static str> {
    let size = |v: f32| v > 0.0 && v <= MAX_SIZE;
    let target = |t: &BlockPos| <[i32; 3]>::from(*t).map(f64::from);
    if !inside(q.feet.into()) || !q.targets.iter().all(|t| inside(target(t))) {
        return Err("a position is inside the world border");
    }
    if !size(q.width) || !size(q.height) {
        return Err("a width and a height are over 0 and at most 4");
    }
    if !(1..=MAX_TARGETS).contains(&q.targets.len()) {
        return Err("a query has 1 to 8 targets");
    }
    if !(0.0..=MAX_RANGE).contains(&q.follow_range) {
        return Err("a follow range is 0 to 64");
    }
    if !(0.0..=MAX_SIZE).contains(&q.step_height) {
        return Err("a step height is 0 to 4");
    }
    if q.max_fall > MAX_FALL || q.reach > MAX_FALL {
        return Err("a fall and a reach are at most 32 blocks");
    }
    Ok(())
}

/// One search of a query, now, and the nodes that it visited: no path for one that is
/// not valid.
pub(crate) fn search<W: PathWorld + ?Sized>(
    world: &W,
    wanted: &PathQuery,
    scratch: &mut Scratch,
) -> (Option<FoundPath>, u32) {
    let Ok(request) = request(wanted) else {
        return (None, 0);
    };
    let path = find_path(world, &request, scratch);
    (path.as_ref().map(found), scratch.visited.max(1))
}

/// The request of a query. The service's entity is given when it is queued.
///
/// # Errors
///
/// A number that no mob has, or a cost of a path type that there is not.
pub(crate) fn request(q: &PathQuery) -> Result<PathRequest, String> {
    check(q)?;
    let mode = match q.mode {
        PathMode::Walk => Mode::Walk,
        PathMode::Swim => Mode::Swim,
        PathMode::Fly => Mode::Fly,
        PathMode::Climb => Mode::Climb,
    };
    let mut mover = Mover::new(mode, q.feet.into(), q.width, q.height);
    mover.step_height = q.step_height;
    mover.max_fall = q.max_fall.cast_signed();
    mover.follow_range = q.follow_range;
    mover.on_ground = q.on_ground;
    mover.in_water = q.in_water;
    mover.can_float = q.can_float;
    mover.can_pass_doors = q.can_pass_doors;
    mover.can_open_doors = q.can_open_doors;
    mover.can_walk_over_fences = q.can_walk_over_fences;
    mover.can_breach = q.can_breach;
    mover.can_walk_on_lava = q.can_walk_on_lava;
    mover.seed = q.seed;
    if q.can_walk_on_lava {
        mover.malus.set(PathType::Lava, 0.0);
    }
    for (name, cost) in &q.costs {
        let kind = PathType::named(name).ok_or_else(|| format!("no path type `{name}`"))?;
        if !cost.is_finite() {
            return Err("a cost is a finite number".to_owned());
        }
        mover.malus.set(kind, *cost);
    }
    Ok(PathRequest {
        entity: EntityId(0),
        mover,
        targets: q.targets.clone(),
        reach: q.reach.cast_signed(),
    })
}

/// A path as a plugin gets it.
pub(crate) fn found(path: &Path) -> FoundPath {
    FoundPath {
        nodes: path.nodes.iter().map(|n| n.pos).collect(),
        target: path.target,
        reached: path.reached,
        distance: path.distance,
        climb_to: path.climb_to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk() -> PathQuery {
        PathQuery::new(0, PathMode::Walk, [0.5, 64.0, 0.5], 0.6, 1.95, [8, 64, 0])
    }

    #[test]
    fn a_query_becomes_a_request_and_numbers_that_no_mob_has_are_refused() {
        assert_eq!(request(&walk()).map(|r| r.reach), Ok(1));
        let bad: [fn(&mut PathQuery); 6] = [
            |q| q.feet.x = f64::NAN,
            |q| q.width = 0.0,
            |q| q.follow_range = 1_000.0,
            |q| q.targets.clear(),
            |q| q.max_fall = 4_000,
            |q| q.costs.push(("lawn".into(), 1.0)),
        ];
        for change in bad {
            let mut q = walk();
            change(&mut q);
            assert!(request(&q).is_err(), "{q:?}");
        }
    }
}
