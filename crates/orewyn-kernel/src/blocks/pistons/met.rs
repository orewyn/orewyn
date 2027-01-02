//! An entity that moving blocks can meet, and how far they may move it.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::drops::size_of;
use crate::kernel::entities::Entity;
use crate::kernel::entities::wounds::mob_size;

/// How far pistons move an entity along one axis in one tick, as vanilla limits it.
const MOST: f64 = 0.51;

/// An entity that moving blocks can meet, for the pushes of one tick.
pub(super) struct Met<'a> {
    pub(super) position: &'a mut [f64; 3],
    pub(super) velocity: &'a mut [f64; 3],
    pub(super) on_ground: bool,
    /// Blocks do not stop it, as they do not stop an armour stand without gravity.
    pub(super) ghost: bool,
    pub(super) width: f64,
    pub(super) height: f64,
    /// A block moved it.
    pub(super) pushed: bool,
    /// How far pistons have moved it along each axis in this tick.
    pub(super) moved: [f64; 3],
}

impl<'a> Met<'a> {
    /// A loose item or orb, or a mob. The caller marks the entity if a block moved it.
    pub(super) fn new(entity: &'a mut Entity, moved: [f64; 3]) -> Option<Self> {
        let loose = entity.loose.as_ref().map(size_of).map(|s| (s, s));
        let (width, height) = loose.or_else(|| mob_size(entity))?;
        Some(Self {
            position: &mut entity.position,
            velocity: &mut entity.velocity,
            on_ground: entity.on_ground,
            ghost: false,
            width,
            height,
            pushed: false,
            moved,
        })
    }

    pub(super) fn body(&self) -> Aabb {
        Aabb::of_entity((*self.position).into(), self.width, self.height)
    }

    /// What is left of `motion` in this tick: a tall mob that two blocks meet, one above the
    /// other, moves once.
    pub(super) fn limit(&mut self, mut motion: [f64; 3]) -> [f64; 3] {
        for (motion, moved) in motion.iter_mut().zip(&mut self.moved) {
            let total = (*moved + *motion).clamp(-MOST, MOST);
            *motion = total - *moved;
            *moved = total;
        }
        motion
    }
}
