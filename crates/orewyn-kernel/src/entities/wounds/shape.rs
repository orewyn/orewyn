//! How big a mob that can be hit is.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::Entity;

/// The width and height of a mob; a baby is half as big, and a cube as big as its size.
pub(crate) fn mob_size(e: &Entity) -> Option<(f64, f64)> {
    let (width, height) = e.posed_size()?;
    let scale = f64::from(e.scale());
    Some((f64::from(width) * scale, f64::from(height) * scale))
}

/// The box in which a mob that can be hit is.
pub(crate) fn mob_box(e: &Entity) -> Option<Aabb> {
    let (width, height) = mob_size(e)?;
    Some(e.opened(Aabb::of_entity(e.position.into(), width, height)))
}
