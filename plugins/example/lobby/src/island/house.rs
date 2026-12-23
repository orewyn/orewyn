//! A framed house with a gabled copper roof, used for the boiler house and the workshop.

use alloc::string::String;

use super::brush::{HANGING, at, log, mix, stairs, trapdoor};
use super::model::Model;
use crate::layout::DECK;

/// A house between two corners of the ground, with walls `height` high.
pub struct House {
    pub x: [i32; 2],
    pub z: [i32; 2],
    pub height: i32,
    pub walls: [&'static str; 2],
}

impl House {
    fn walls(&self, m: &mut Model) {
        let [x0, x1] = self.x;
        let [z0, z1] = self.z;
        for x in x0..=x1 {
            for z in z0..=z1 {
                let (on_x, on_z) = (x == x0 || x == x1, z == z0 || z == z1);
                if !(on_x || on_z) {
                    continue;
                }
                let post = on_x && on_z || on_z && (x - x0) % 4 == 0 || on_x && (z - z0) % 4 == 0;
                for dy in 1..=self.height {
                    let p = at(x, DECK + dy, z);
                    if post {
                        m.put(p, &log("stripped_dark_oak", "y"));
                    } else if dy == self.height || dy == self.height / 2 + 1 {
                        m.put(p, &log("stripped_dark_oak", if on_z { "x" } else { "z" }));
                    } else if dy == 1 {
                        m.put(p, "minecraft:polished_blackstone_bricks");
                    } else {
                        m.put(p, mix(p, &self.walls));
                    }
                }
                // Windows between the posts, two high, with a sill.
                let mid = !post && (on_z && (x - x0) % 4 == 2 || on_x && (z - z0) % 4 == 2);
                if mid {
                    for dy in [3, 4] {
                        m.put(at(x, DECK + dy, z), "minecraft:orange_stained_glass_pane");
                    }
                }
            }
        }
    }

    /// The roof: stairs that climb from the two long sides to a ridge along x.
    fn roof(&self, m: &mut Model) {
        let [x0, x1] = self.x;
        let [z0, z1] = self.z;
        let span = (z1 - z0) / 2 + 1;
        for step in 0..=span {
            let y = DECK + self.height + 1 + step;
            let (north, south) = (z0 - 1 + step, z1 + 1 - step);
            for x in x0 - 1..=x1 + 1 {
                if north < south {
                    m.put(
                        at(x, y, north),
                        &stairs("waxed_oxidized_cut_copper", "south", false),
                    );
                    m.put(
                        at(x, y, south),
                        &stairs("waxed_oxidized_cut_copper", "north", false),
                    );
                } else if north == south {
                    m.put(at(x, y, north), "minecraft:waxed_cut_copper");
                }
            }
            // The gable ends.
            for z in north + 1..south {
                for x in [x0, x1] {
                    m.put(at(x, y, z), self.walls[0]);
                }
            }
            if north >= south {
                break;
            }
        }
        for x in [x0, x1] {
            m.put(
                at(x, DECK + self.height + 3, (z0 + z1) / 2),
                "minecraft:glowstone",
            );
        }
    }

    /// A door on the west or south side, with a lantern on each side of it.
    fn door(&self, m: &mut Model, west: bool) -> Result<(), String> {
        let [x0, _] = self.x;
        let [z0, z1] = self.z;
        let [mx, mz] = [(self.x[0] + self.x[1]) / 2, (z0 + z1) / 2];
        if west {
            m.fill(
                [x0, DECK + 1, mz - 1],
                [x0, DECK + 3, mz + 1],
                "minecraft:air",
            )?;
            for dz in [-2, 2] {
                m.put(
                    at(x0 - 1, DECK + 4, mz + dz),
                    &trapdoor("dark_oak", "west", true, false),
                );
                m.put(at(x0 - 1, DECK + 3, mz + dz), HANGING);
            }
        } else {
            m.fill(
                [mx - 1, DECK + 1, z1],
                [mx + 1, DECK + 3, z1],
                "minecraft:air",
            )?;
            for dx in [-2, 2] {
                m.put(
                    at(mx + dx, DECK + 4, z1 + 1),
                    &trapdoor("dark_oak", "south", true, false),
                );
                m.put(at(mx + dx, DECK + 3, z1 + 1), HANGING);
            }
        }
        Ok(())
    }

    pub fn build(&self, m: &mut Model, west_door: bool) -> Result<(), String> {
        self.walls(m);
        self.roof(m);
        self.door(m, west_door)
    }
}
