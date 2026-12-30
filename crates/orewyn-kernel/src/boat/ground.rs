//! The ground under a boat that slides.

use orewyn_shared::world::Vec3;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Aabb;

use super::float::{Sea, ceil, floor};

/// The cells of `slab` and one around it, without the edges of that box, by `x`, then `z`,
/// then `y`.
fn cells_around(slab: Aabb) -> impl Iterator<Item = [i32; 3]> {
    let [x0, y0, z0] = <[f64; 3]>::from(slab.min).map(|v| floor(v) - 1);
    let [x1, y1, z1] = <[f64; 3]>::from(slab.max).map(|v| ceil(v) + 1);
    (x0..x1).flat_map(move |x| {
        (z0..z1).flat_map(move |z| {
            let edges = u8::from(x == x0 || x == x1 - 1) + u8::from(z == z0 || z == z1 - 1);
            (y0..y1)
                .filter(move |&y| edges == 0 || (edges == 1 && y != y0 && y != y1 - 1))
                .map(move |y| [x, y, z])
        })
    })
}

impl Sea<'_> {
    /// The mean friction of the blocks right under the box; 0 with none.
    pub(super) fn friction(&self, body: Aabb) -> f32 {
        let slab = Aabb {
            min: [body.min.x, body.min.y - 0.001, body.min.z].into(),
            max: [body.max.x, body.min.y, body.max.z].into(),
        };
        let (mut sum, mut count) = (0.0_f32, 0_u16);
        for cell in cells_around(slab) {
            if let Some(friction) = self.block_friction(cell, slab) {
                sum += friction;
                count += 1;
            }
        }
        if count == 0 {
            0.0
        } else {
            sum / f32::from(count)
        }
    }

    /// The friction of the block at `pos`, if its collision boxes meet `slab`.
    fn block_friction(&self, [x, y, z]: [i32; 3], slab: Aabb) -> Option<f32> {
        let state = self.chunks.state([x, y, z])?;
        let origin: Vec3 = [x, y, z].map(f64::from).into();
        let meets = self.physics.boxes(state).iter().any(|b| {
            Aabb {
                min: b.min + origin,
                max: b.max + origin,
            }
            .intersects(&slab)
        });
        let name = self.chunks.registry()?.block_name(state)?;
        // ponytail: the blocks of the game that are not as slippery as the rest.
        (meets && name != "minecraft:lily_pad").then_some(match name {
            "minecraft:ice" | "minecraft:packed_ice" | "minecraft:frosted_ice" => 0.98,
            "minecraft:blue_ice" => 0.989,
            "minecraft:slime_block" => 0.8,
            _ => 0.6,
        })
    }
}
