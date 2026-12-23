//! The workshop, with two meshing gears on its front.

use alloc::string::String;

use super::brush::at;
use super::house::House;
use super::model::Model;
use crate::layout::{DECK, GEAR};

/// A toothed wheel that faces south: a thin rim with eight teeth, four spokes and a gold
/// hub. Open spokes keep it readable against the wall behind.
fn gear(m: &mut Model, (cx, cy, z): (i32, i32, i32), radius: i32, rim: &str) {
    let reach = radius + 1;
    let diagonal = radius * 7 / 10 + 1;
    for u in -reach..=reach {
        for v in -reach..=reach {
            let d2 = u * u + v * v;
            let (au, av) = (u.abs(), v.abs());
            let on_rim = d2 >= radius * radius - radius && d2 <= radius * radius + radius;
            let tooth = au.min(av) == 0 && au.max(av) == reach || au == diagonal && av == diagonal;
            let p = at(cx + u, cy + v, z);
            if d2 <= 1 {
                m.put(p, "minecraft:gold_block");
            } else if on_rim || tooth {
                m.put(p, rim);
            } else if d2 < radius * radius && au.min(av) == 0 {
                m.put(p, "minecraft:stripped_dark_oak_wood[axis=y]");
            }
        }
    }
}

pub fn build(m: &mut Model) -> Result<(), String> {
    let house = House {
        x: [10, 22],
        z: [-23, -15],
        height: 8,
        walls: ["minecraft:stone_bricks", "minecraft:cracked_stone_bricks"],
    };
    house.build(m, true)?;
    let front = GEAR.z - 1;
    gear(
        m,
        (GEAR.x, GEAR.y, front),
        5,
        "minecraft:waxed_copper_block",
    );
    gear(
        m,
        (GEAR.x + 8, DECK + 4, front + 1),
        3,
        "minecraft:waxed_weathered_copper",
    );
    Ok(())
}
