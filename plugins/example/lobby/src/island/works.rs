//! The works: the boiler house with its chimneys, and the riveted copper boiler.

use alloc::string::String;

use orewyn::satchel::shapes::{self, Fill};

use super::brush::{at, stairs};
use super::house::House;
use super::model::Model;
use super::tower::{cornice, inward, ring};
use crate::layout::{BOILER, CHIMNEYS, DECK};

fn chimneys(m: &mut Model) -> Result<(), String> {
    for (base, height) in CHIMNEYS {
        m.shape(
            shapes::cylinder(base, 2.0, height, Fill::Hollow),
            "minecraft:bricks",
        )?;
        let top = base.y + i32::try_from(height).unwrap_or(0);
        for y in [base.y + 6, top - 4] {
            ring(base.x, base.z, 2, |x, z, side| {
                m.put(
                    at(x, y, z),
                    &stairs("polished_blackstone", inward(side), true),
                );
            });
        }
        cornice(m, (base.x, top - 1, base.z), 1, "polished_blackstone_brick");
        m.shape(
            shapes::cylinder(at(base.x, top, base.z), 2.0, 2, Fill::Hollow),
            "minecraft:polished_blackstone_bricks",
        )?;
        m.put(
            at(base.x, top, base.z),
            "minecraft:campfire[facing=north,lit=true,signal_fire=true,waterlogged=false]",
        );
        m.put(at(base.x, top - 1, base.z), "minecraft:hay_block[axis=y]");
    }
    Ok(())
}

/// A tank on its side along x, with bands, end plates, legs and a relief valve.
fn boiler(m: &mut Model) {
    let (bx, by, bz) = (BOILER.x, BOILER.y, BOILER.z);
    for dx in -6_i32..=6 {
        for dy in -3_i32..=3 {
            for dz in -3_i32..=3 {
                let d2 = dy * dy + dz * dz;
                let end = dx.abs() == 6;
                if d2 > 11 || end && d2 > 6 || !end && d2 < 5 && dx.abs() < 5 {
                    continue;
                }
                let block = if dx.rem_euclid(4) == 0 {
                    "minecraft:waxed_weathered_cut_copper"
                } else if end {
                    "minecraft:waxed_exposed_copper"
                } else {
                    "minecraft:waxed_copper_block"
                };
                m.put(at(bx + dx, by + dy, bz + dz), block);
            }
        }
    }
    // Legs, a firebox with its glow, and the valve.
    for dx in [-4, 4] {
        for dz in [-2, 2] {
            for y in DECK + 1..by - 1 {
                m.add(
                    at(bx + dx, y, bz + dz),
                    "minecraft:polished_blackstone_wall",
                );
            }
        }
    }
    for dx in -2..=2 {
        m.put(
            at(bx + dx, DECK + 1, bz),
            "minecraft:campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]",
        );
    }
    m.put(at(bx, by + 4, bz), "minecraft:waxed_chiseled_copper");
    m.put(
        at(bx, by + 5, bz),
        "minecraft:lightning_rod[facing=up,powered=false,waterlogged=false]",
    );
    // A pipe off the west end, down into the ground.
    for dx in 7..=9 {
        m.put(at(bx - dx, by, bz), "minecraft:waxed_exposed_cut_copper");
    }
    for y in DECK + 1..by {
        m.put(at(bx - 9, y, bz), "minecraft:waxed_exposed_cut_copper");
    }
}

pub fn build(m: &mut Model) -> Result<(), String> {
    let house = House {
        x: [12, 24],
        z: [8, 16],
        height: 7,
        walls: ["minecraft:bricks", "minecraft:bricks"],
    };
    house.build(m, true)?;
    chimneys(m)?;
    boiler(m);
    Ok(())
}
