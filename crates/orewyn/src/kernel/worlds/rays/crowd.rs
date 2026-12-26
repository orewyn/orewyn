//! The boxes of one world that a ray can hit, and the first of them on a line.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::rays::{Entities, EntityHit, Ray, RayHit};

use crate::kernel::worlds::EntityKey;
use crate::plugin::contracts::Handle;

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

/// The targets of one world, in the order of their west sides.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in super::super) struct Crowd {
    targets: Vec<Target>,
    widest: f64,
}

impl Crowd {
    pub(super) fn new(mut targets: Vec<Target>) -> Self {
        targets.sort_by(|a, b| a.body.min[0].total_cmp(&b.body.min[0]));
        let widest = targets
            .iter()
            .map(|t| t.body.max[0] - t.body.min[0])
            .fold(0.0, f64::max);
        Self { targets, widest }
    }

    /// The first of `what` on the way of `ray`, with the share of the way that lies before it.
    ///
    /// `ponytail:` looks at every box between the ends of the ray along x. Upgrade path: the
    /// spatial grids of the regions, once they hold sizes.
    pub(super) fn first(
        &self,
        ray: &Ray,
        what: &Entities,
        asker: (&str, &str),
    ) -> Option<(f64, RayHit)> {
        let margin = f64::from(what.margin);
        let (west, east) = (ray.from[0].min(ray.to[0]), ray.from[0].max(ray.to[0]));
        let from = self
            .targets
            .partition_point(|t| t.body.min[0] < west - margin - self.widest);
        let mut best: Option<(f64, Side, &Target)> = None;
        let near = self.targets.get(from..).unwrap_or_default();
        for target in near.iter().take_while(|t| t.body.min[0] <= east + margin) {
            let body = target.body.shrunk(-margin);
            let limit = best.map_or(1.0, |(t, ..)| t);
            let hit = if holds(&body, ray.from) {
                Some((0.0, facing(ray)))
            } else {
                body.entered_by(ray.from, ray.to, limit)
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
                point: along(ray, t),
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
    (0..3).all(|a| body.min.get(a) <= at.get(a) && at.get(a) < body.max.get(a))
}

/// The side that faces where a ray comes from, for one that starts inside a box.
fn facing(ray: &Ray) -> Side {
    let [x, y, z] = [0, 1, 2].map(|a| {
        ray.to.get(a).copied().unwrap_or_default() - ray.from.get(a).copied().unwrap_or_default()
    });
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
        at(ray.from[0], ray.to[0]),
        at(ray.from[1], ray.to[1]),
        at(ray.from[2], ray.to[2]),
    ]
}

/// The share of the way of `ray` that lies before `point`.
pub(super) fn share(ray: &Ray, point: [f64; 3]) -> f64 {
    let square =
        |a: [f64; 3], b: [f64; 3]| -> f64 { a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum() };
    let way = square(ray.to, ray.from);
    if way > 0.0 {
        (square(point, ray.from) / way).sqrt()
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(uuid: u128, x: f64) -> Target {
        Target {
            uuid,
            kind: "zombie",
            owner: None,
            player: None,
            body: Aabb::of_entity([x, 0.0, 0.0], 0.6, 2.0),
        }
    }

    fn first(crowd: &Crowd, from: f64, to: f64, what: &Entities) -> Option<u128> {
        let ray = Ray::new([from, 1.0, 0.0], [to, 1.0, 0.0]);
        match crowd.first(&ray, what, ("", ""))? {
            (_, RayHit::Entity(hit)) => Some(hit.uuid),
            (_, RayHit::Block(_)) => None,
        }
    }

    #[test]
    fn the_nearest_box_on_the_way_is_hit_in_either_direction() {
        let crowd = Crowd::new(vec![target(3, 30.0), target(1, 10.0), target(2, 20.0)]);
        let all = Entities::default();
        assert_eq!(first(&crowd, 0.0, 40.0, &all), Some(1));
        assert_eq!(first(&crowd, 40.0, 0.0, &all), Some(3));
        assert_eq!(first(&crowd, 0.0, 9.0, &all), None);
        // Inside a box, that box is hit at once.
        assert_eq!(first(&crowd, 20.0, 40.0, &all), Some(2));
    }

    #[test]
    fn a_skipped_box_is_passed_and_a_margin_reaches_further() {
        let crowd = Crowd::new(vec![target(1, 10.0), target(2, 20.0)]);
        let skip = Entities {
            skip: vec![1],
            ..Entities::default()
        };
        assert_eq!(first(&crowd, 0.0, 40.0, &skip), Some(2));
        let wide = Entities {
            margin: 1.0,
            ..Entities::default()
        };
        assert_eq!(first(&crowd, 0.0, 9.0, &wide), Some(1));
    }
}
