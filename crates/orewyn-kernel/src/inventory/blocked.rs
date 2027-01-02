//! The containers that stay shut, as vanilla keeps them: a chest under a solid block or a
//! sitting cat, an ender chest under a solid block, and a shulker box whose lid has no room.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::Aabb;

use super::container::Kind;
use crate::kernel::boat::{HEIGHT, WIDTH};
use crate::kernel::entities::Entity;
use crate::kernel::movement::Loaded;
use crate::kernel::tick::State;

/// How far the lid of a shulker box rises.
const LID: f64 = 0.5;
/// What vanilla takes off the box of the lid, so that what only touches it is no hindrance.
const TOUCH: f64 = 1.0e-6;

/// The box of `e`, if it is a cat that sits.
pub(crate) fn sitting_cat(e: &Entity) -> Option<Aabb> {
    e.tame.filter(|t| t.sitting)?;
    e.kind.info().filter(|k| k.name == "cat")?;
    let body = e.living.as_ref()?;
    let [height, ..] = body.build.heights;
    let width = f64::from(body.build.width);
    Some(Aabb::of_entity(e.position.into(), width, f64::from(height)))
}

impl State {
    /// Whether the container at `pos` cannot open.
    pub(super) fn is_blocked(&mut self, world: &str, pos: Pos) -> bool {
        let Some((kind, halves)) = self.container_at(world, pos) else {
            return false;
        };
        match kind {
            Kind::Ender => self.roofed(world, pos),
            // Either half holds a large chest shut.
            _ if kind.is_chest() => halves
                .into_iter()
                .any(|at| self.roofed(world, at) || self.cat_sits_on(world, at)),
            // A lid that is already up does not ask again.
            Kind::Shulker => self.openers(world, pos) == 0 && !self.lid_has_room(world, pos),
            _ => false,
        }
    }

    fn roofed(&self, world: &str, pos: Pos) -> bool {
        self.chunks.get(world).is_some_and(|c| c.roofed(pos))
    }

    /// Whether a cat sits in the block over `pos`.
    fn cat_sits_on(&mut self, world: &str, [x, y, z]: Pos) -> bool {
        let area = Aabb::of_block([x, y + 1, z].into());
        let near = self.entities.all.near(world, &area);
        near.iter().any(|id| {
            let cat = self.entities.all.get(id).and_then(sitting_cat);
            cat.is_some_and(|body| body.intersects(&area))
        })
    }

    /// Whether no block, boat or shulker is where the lid of the shulker box at `pos` opens to.
    fn lid_has_room(&mut self, world: &str, pos: Pos) -> bool {
        let Some(lid) = self.lid_box(world, pos) else {
            return true;
        };
        let near = self.entities.all.near(world, &lid);
        let shulker = near.iter().any(|id| {
            self.entities.all.get(id).is_some_and(|e| {
                e.kind.info().is_some_and(|k| k.name == "shulker")
                    && Aabb::of_entity(e.position.into(), 1.0, 1.0).intersects(&lid)
            })
        });
        let Some(chunks) = self.chunks.get(world) else {
            return true;
        };
        let boat = chunks
            .boats
            .iter()
            .any(|(_, b)| Aabb::of_entity(b.position.into(), WIDTH, HEIGHT).intersects(&lid));
        let physics = chunks.providers.physics.as_deref();
        !shulker && !boat && physics.is_none_or(|p| p.is_free(&Loaded::new(Some(chunks)), lid))
    }

    /// The box that the lid of the shulker box at `pos` sweeps: half a block beyond the face
    /// that it looks to.
    fn lid_box(&self, world: &str, pos: Pos) -> Option<Aabb> {
        let chunks = self.chunks.get(world)?;
        let properties = &chunks.registry()?.state(chunks.state(pos)?)?.properties;
        let facing = properties.iter().find(|(name, _)| &**name == "facing")?;
        let (axis, up) = match &*facing.1 {
            "down" => (1, false),
            "up" => (1, true),
            "north" => (2, false),
            "south" => (2, true),
            "west" => (0, false),
            "east" => (0, true),
            _ => return None,
        };
        let lid = Aabb::of_block(pos.into());
        let [mut low, mut high] = [lid.min, lid.max].map(<[f64; 3]>::from);
        let (min, max) = (low.get_mut(axis)?, high.get_mut(axis)?);
        (*min, *max) = if up {
            (*max, *max + LID)
        } else {
            (*min - LID, *min)
        };
        let swept = Aabb {
            min: low.into(),
            max: high.into(),
        };
        Some(swept.shrunk(TOUCH))
    }
}
