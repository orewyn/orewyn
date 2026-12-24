//! `host:rays/query`: the first block or entity on a line, from the chunks that plugins read
//! and the boxes that the last tick published
//! ([ADR i0523](../../../../../docs/adr/i0523-plugins-trace-rays-in-the-call.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use orewyn_shared::world::db;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::rays::{MAX_RAY_BLOCKS, MAX_RAY_FILTERS, MAX_RAYS, Ray, RayHit, Shape};

use super::collide::Published;
use super::{Worlds, lock_err};
pub(crate) use crowd::Target;
use crowd::{Crowd, share};

/// The largest list of rays of one call, in bytes.
const MAX_BYTES: usize = 1 << 20;
/// The widest that a ray may widen a box.
const MAX_MARGIN: f32 = 16.0;

mod crowd;

fn read(bytes: &[u8]) -> Result<Vec<Ray>, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!(
            "the rays of one call are at most {MAX_BYTES} bytes"
        ));
    }
    let rays: Vec<Ray> = db::decode(bytes).ok_or("the rays are not a list of rays")?;
    if rays.len() > MAX_RAYS {
        return Err(format!("at most {MAX_RAYS} rays in one call"));
    }
    let mut crossed = 0.0;
    for ray in &rays {
        if !ray.from.iter().chain(&ray.to).all(|v| v.is_finite()) {
            return Err("a ray needs finite points".to_owned());
        }
        if let Some(entities) = &ray.entities
            && !(0.0..=MAX_MARGIN).contains(&entities.margin)
        {
            return Err(format!("the margin of a ray is 0 to {MAX_MARGIN}"));
        }
        let filters = [
            ray.blocks.as_ref().map_or(0, |b| b.through.len()),
            ray.entities.as_ref().map_or(0, |e| e.kinds.len()),
            ray.entities.as_ref().map_or(0, |e| e.skip.len()),
        ];
        if filters.iter().any(|&n| n > MAX_RAY_FILTERS) {
            return Err(format!(
                "each list of a ray holds at most {MAX_RAY_FILTERS} entries"
            ));
        }
        if ray.blocks.is_some() {
            let way = ray.from.iter().zip(ray.to).map(|(a, b)| (b - a).abs());
            crossed += way.sum::<f64>() + 3.0;
        }
    }
    #[expect(clippy::cast_precision_loss, reason = "a small constant")]
    if crossed > MAX_RAY_BLOCKS as f64 {
        return Err(format!(
            "the rays of one call cross at most {MAX_RAY_BLOCKS} blocks"
        ));
    }
    Ok(rays)
}

/// What rays can hit, published by the kernel while a plugin may ask.
#[derive(Debug, Default)]
pub(super) struct Targets {
    wanted: AtomicBool,
    of: RwLock<BTreeMap<String, Crowd>>,
}

impl Worlds {
    /// Says that a plugin imports `trace`, so the kernel publishes the boxes from now on.
    pub(crate) fn want_targets(&self) {
        self.targets.wanted.store(true, Ordering::Relaxed);
    }

    pub(crate) fn wants_targets(&self) -> bool {
        self.targets.wanted.load(Ordering::Relaxed)
    }

    /// Replaces the boxes of every world.
    pub(crate) fn publish_targets(&self, targets: BTreeMap<String, Vec<Target>>) {
        if let Ok(mut held) = self.targets.of.write() {
            *held = targets
                .into_iter()
                .map(|(world, targets)| (world, Crowd::new(targets)))
                .collect();
        }
    }

    fn physics_of(&self, world: &str) -> Result<Option<Arc<dyn Physics>>, String> {
        let physics = self.physics.read().map_err(|_| lock_err())?;
        Ok(physics.of(world))
    }

    /// Answers `trace` for a copy of `plugin`: the bytes of a hit or none for each ray.
    ///
    /// # Errors
    ///
    /// Rays that cannot be read or cross too many blocks, or blocks in a world without
    /// physics or without the shapes that a ray asks for.
    pub(crate) fn trace(&self, plugin: &str, world: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let rays = read(bytes)?;
        let physics = self.physics_of(world)?;
        let chunks = self.chunks.read().map_err(|_| lock_err())?;
        let blocks = Published::of(&chunks, world);
        let targets = self.targets.of.read().map_err(|_| lock_err())?;
        let crowd = targets.get(world);
        let hit = |ray: &Ray| -> Result<Option<RayHit>, String> {
            let block = match &ray.blocks {
                Some(what) => {
                    let physics = physics
                        .as_ref()
                        .ok_or_else(|| format!("world `{world}` has no physics"))?;
                    if what.shape == Shape::Outline && !physics.has_outlines() {
                        return Err("the data has no outline shapes: run \
                                    `cargo xtask extract-data`"
                            .to_owned());
                    }
                    physics
                        .trace(&blocks, ray.from, ray.to, what)
                        .map(|hit| (share(ray, hit.point), RayHit::Block(hit)))
                }
                None => None,
            };
            let entity = ray
                .entities
                .as_ref()
                .zip(crowd)
                .and_then(|(what, crowd)| crowd.first(ray, what, (plugin, world)));
            let first = [block, entity].into_iter().flatten();
            Ok(first.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, hit)| hit))
        };
        let hits = rays.iter().map(hit).collect::<Result<Vec<_>, _>>()?;
        Ok(db::encode(&hits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_that_cross_a_world_are_refused() {
        let far = db::encode(&vec![Ray::new([0.0; 3], [1.0e9, 0.0, 0.0])]);
        assert!(read(&far).is_err());
        let not_finite = db::encode(&vec![Ray::new([f64::NAN; 3], [0.0; 3])]);
        assert!(read(&not_finite).is_err());
        let mut long = Ray::new([0.0; 3], [1.0; 3]).and_entities();
        if let Some(entities) = &mut long.entities {
            entities.skip = vec![0; MAX_RAY_FILTERS + 1];
        }
        assert!(read(&db::encode(&vec![long])).is_err());
    }
}
