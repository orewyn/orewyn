//! The viewers of a world, some with a view distance of their own.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::shape::Shape;
use super::world::WorldChunks;

/// The viewers whose view distance is not the world's, and shapes by distance.
#[derive(Default)]
pub(super) struct Radii {
    pub(super) other: BTreeMap<ChunkPos, u32>,
    shapes: BTreeMap<u32, Arc<Shape>>,
}

impl WorldChunks {
    /// Moves the tickets to these viewers. `radii` has those whose view distance is not the
    /// world's.
    pub(super) fn set_viewers(&mut self, viewers: &[ChunkPos], radii: BTreeMap<ChunkPos, u32>) {
        let mut now = viewers.to_vec();
        now.sort_unstable();
        now.dedup();
        if now == self.viewers && radii == self.radii.other {
            return;
        }
        let before = std::mem::replace(&mut self.viewers, now);
        let old = std::mem::replace(&mut self.radii.other, radii);
        let default = self.settings.view_distance;
        let had = |v: &ChunkPos| {
            let there = before.binary_search(v).is_ok();
            there.then(|| old.get(v).copied().unwrap_or(default))
        };
        // The new tickets first: a chunk that both views hold never looks unwanted.
        for i in 0..self.viewers.len() {
            if let Some(v) = self.viewers.get(i).copied()
                && had(&v) != Some(self.radius_at(v))
            {
                let shape = self.shape_of(self.radius_at(v));
                self.add_shape(v, &shape);
            }
        }
        for &v in &before {
            let stays = self.viewers.binary_search(&v).is_ok();
            if let Some(radius) = had(&v)
                && (!stays || radius != self.radius_at(v))
            {
                let shape = self.shape_of(radius);
                self.remove_shape(v, &shape);
            }
        }
        // Last: what a viewer wants now is placed before what is only looked ahead at.
        self.look_ahead(&before);
    }

    /// The view distance of the viewer in this chunk.
    pub(super) fn radius_at(&self, viewer: ChunkPos) -> u32 {
        let other = self.radii.other.get(&viewer).copied();
        other.unwrap_or(self.settings.view_distance)
    }

    /// The shape of a view distance. There are at most 31, kept as long as the world.
    pub(super) fn shape_of(&mut self, view_distance: u32) -> Arc<Shape> {
        if view_distance == self.settings.view_distance {
            return Arc::clone(&self.shape);
        }
        let shape = self.radii.shapes.entry(view_distance);
        Arc::clone(shape.or_insert_with(|| Arc::new(Shape::new(&self.pipeline, view_distance))))
    }
}
