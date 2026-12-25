//! The ground under a boat that slides (`AbstractBoat.getGroundFriction`).

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Aabb;

use super::float::{Sea, ceil, floor};

impl Sea<'_> {
    /// The mean friction of the blocks right under the box; 0 with none (`getGroundFriction`).
    // complexity: 21, from before the limit (#1446)
    pub(super) fn friction(&self, body: Aabb) -> f32 {
        let slab = Aabb {
            min: [body.min[0], body.min[1] - 0.001, body.min[2]],
            max: [body.max[0], body.min[1], body.max[2]],
        };
        let [x0, y0, z0] = slab.min.map(|v| floor(v) - 1);
        let [x1, y1, z1] = slab.max.map(|v| ceil(v) + 1);
        let (mut sum, mut count) = (0.0_f32, 0_u16);
        for x in x0..x1 {
            for z in z0..z1 {
                let edges = u8::from(x == x0 || x == x1 - 1) + u8::from(z == z0 || z == z1 - 1);
                for y in y0..y1 {
                    if edges == 2 || (edges == 1 && (y == y0 || y == y1 - 1)) {
                        continue;
                    }
                    if let Some(friction) = self.block_friction([x, y, z], slab) {
                        sum += friction;
                        count += 1;
                    }
                }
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
        let origin = [x, y, z].map(f64::from);
        let meets = self.physics.boxes(state).iter().any(|b| {
            Aabb {
                min: std::array::from_fn(|a| b.min[a] + origin[a]),
                max: std::array::from_fn(|a| b.max[a] + origin[a]),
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
