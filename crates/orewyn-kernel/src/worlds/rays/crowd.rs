//! The boxes of one world that a ray can hit, and the first of them on a line.

use std::cmp::Ordering;
use std::sync::Arc;

use imbl::OrdMap;
use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::rays::{Entities, EntityHit, Ray, RayHit};

use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;
use orewyn_contracts::contracts::Handle;

/// An entity or a player that a ray can hit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    pub uuid: u128,
    pub kind: &'static str,
    pub owner: Option<EntityKey>,
    /// The handle of a player.
    pub player: Option<Handle>,
    pub body: Aabb,
}

/// A number of blocks along x, in the order of [`f64::total_cmp`].
#[derive(Debug, Clone, Copy)]
struct Along(f64);

impl PartialEq for Along {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Along {}

impl PartialOrd for Along {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Along {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The targets of one world, in the order of their west sides, so that one that moves is
/// put in its place without a sort of the others.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Crowd {
    targets: OrdMap<(Along, EntityId), Arc<Target>>,
    /// How many targets have each width along x.
    widths: OrdMap<Along, u32>,
}

fn width(target: &Target) -> Along {
    Along(target.body.max.x - target.body.min.x)
}

impl Crowd {
    pub(crate) fn insert(&mut self, id: EntityId, target: Target) {
        *self.widths.entry(width(&target)).or_default() += 1;
        let at = (Along(target.body.min.x), id);
        self.targets.insert(at, Arc::new(target));
    }

    /// Takes away the target of `id` whose west side is at `west`.
    pub(crate) fn remove(&mut self, id: EntityId, west: f64) {
        let Some(gone) = self.targets.remove(&(Along(west), id)) else {
            return;
        };
        let width = width(&gone);
        if let Some(n) = self.widths.get_mut(&width) {
            *n -= 1;
            if *n == 0 {
                self.widths.remove(&width);
            }
        }
    }

    pub(crate) fn get(&self, id: EntityId, west: f64) -> Option<&Target> {
        self.targets.get(&(Along(west), id)).map(Arc::as_ref)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// The first of `what` on the way of `ray`, with the share of the way that lies before it.
    ///
    /// `ponytail:` looks at every box between the ends of the ray along x. Upgrade path: the
    /// spatial grids of the worlds, once they hold sizes.
    pub(super) fn first(
        &self,
        ray: &Ray,
        what: &Entities,
        asker: (&str, &str),
    ) -> Option<(f64, RayHit)> {
        let margin = f64::from(what.margin);
        let (from_point, to_point) = (<[f64; 3]>::from(ray.from), <[f64; 3]>::from(ray.to));
        let (west, east) = (ray.from.x.min(ray.to.x), ray.from.x.max(ray.to.x));
        let widest = self.widths.get_max().map_or(0.0, |(w, _)| w.0.max(0.0));
        let start = (Along(west - margin - widest), EntityId(0));
        let mut best: Option<(f64, Side, &Target)> = None;
        let near = self
            .targets
            .range(start..)
            .map(|(_, target)| target.as_ref());
        for target in near.take_while(|t| t.body.min.x <= east + margin) {
            let body = target.body.shrunk(-margin);
            let limit = best.map_or(1.0, |(t, ..)| t);
            let hit = if holds(&body, from_point) {
                Some((0.0, facing(ray)))
            } else {
                body.entered_by(from_point.into(), to_point.into(), limit)
            };
            // The lists of the plugin are looked through only for a box that is nearer.
            if let Some((t, face)) = hit
                && named(what, target)
            {
                best = Some((t, face, target));
            }
        }
        best.map(|(t, face, target)| {
            let (plugin, world) = asker;
            let number = target.owner.as_ref();
            let hit = EntityHit {
                uuid: target.uuid,
                kind: target.kind.to_owned(),
                number: number
                    .filter(|k| k.plugin == plugin && k.world == world)
                    .map(|k| k.number),
                player: target.player.map(|h| (h.slot, h.generation)),
                face,
                point: along(ray, t).into(),
            };
            (t, RayHit::Entity(hit))
        })
    }
}

/// Whether the filters of a ray let it hit `target`. Loose items and orbs, which vanilla
/// never picks, are hit only by name.
fn named(what: &Entities, target: &Target) -> bool {
    !what.skip.contains(&target.uuid)
        && if what.kinds.is_empty() {
            !matches!(target.kind, "item" | "experience_orb")
        } else {
            what.kinds.iter().any(|k| k == target.kind)
        }
}

fn holds(body: &Aabb, at: [f64; 3]) -> bool {
    let [low, high] = [body.min, body.max].map(<[f64; 3]>::from);
    (0..3).all(|a| low.get(a) <= at.get(a) && at.get(a) < high.get(a))
}

/// The side that faces where a ray comes from, for one that starts inside a box.
fn facing(ray: &Ray) -> Side {
    let orewyn_shared::world::Vec3 { x, y, z } = ray.to - ray.from;
    if y.abs() >= x.abs() && y.abs() >= z.abs() {
        if y > 0.0 { Side::Down } else { Side::Up }
    } else if x.abs() > z.abs() {
        if x > 0.0 { Side::West } else { Side::East }
    } else if z > 0.0 {
        Side::North
    } else {
        Side::South
    }
}

fn along(ray: &Ray, t: f64) -> [f64; 3] {
    let at = |a: f64, b: f64| a + t * (b - a);
    [
        at(ray.from.x, ray.to.x),
        at(ray.from.y, ray.to.y),
        at(ray.from.z, ray.to.z),
    ]
}

/// The share of the way of `ray` that lies before `point`.
pub(super) fn share(ray: &Ray, point: [f64; 3]) -> f64 {
    let square =
        |a: [f64; 3], b: [f64; 3]| -> f64 { a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum() };
    let (from, to) = (ray.from.into(), ray.to.into());
    let way = square(to, from);
    if way > 0.0 {
        (square(point, from) / way).sqrt()
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
