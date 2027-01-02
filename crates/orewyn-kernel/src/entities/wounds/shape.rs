//! How big a mob that can be hit is.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::Entity;

/// The width and height of a mob; a baby has its own size, and a cube is as big as its size.
pub(crate) fn mob_size(e: &Entity) -> Option<(f64, f64)> {
    let (width, height) = e.posed_size()?;
    Some((f64::from(width), f64::from(height)))
}

/// The box in which a mob that can be hit is.
pub(crate) fn mob_box(e: &Entity) -> Option<Aabb> {
    let (width, height) = mob_size(e)?;
    Some(e.opened(Aabb::of_entity(e.position.into(), width, height)))
}
