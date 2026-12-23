//! What makes the island lived in: trees, flower beds, benches and market stalls. The stall
//! is a Sponge schematic, as `WorldEdit` saves it; replace the file to change the stalls.

use alloc::string::{String, ToString};

use orewyn::satchel::schematic::Schematic;

use super::brush::{HANGING, at, hash, leaves, log, mix, stairs, trapdoor};
use super::model::Model;
use crate::layout::DECK;

const STALL: &[u8] = include_bytes!("../../assets/stall.schem");

/// A round tree with a lantern under the crown.
fn tree(m: &mut Model, x: i32, z: i32, height: i32, foliage: &str) {
    let y = DECK + 1;
    for dy in 0..height {
        m.put(at(x, y + dy, z), &log("oak", "y"));
    }
    let top = y + height;
    for dx in -3_i32..=3 {
        for dy in -2_i32..=2 {
            for dz in -3_i32..=3 {
                let d2 = dx * dx + dy * dy * 2 + dz * dz;
                let ragged = i32::try_from(hash(x + dx, top + dy, z + dz) % 4).unwrap_or(0);
                if d2 <= 9 + ragged {
                    let p = at(x + dx, top + dy, z + dz);
                    let kind = mix(p, &[foliage, foliage, foliage, "flowering_azalea"]);
                    m.add(p, &leaves(kind));
                }
            }
        }
    }
    if m.get(at(x + 2, top - 3, z)).is_none() {
        m.add(at(x + 2, top - 2, z), &leaves(foliage));
        m.put(at(x + 2, top - 3, z), HANGING);
    }
}

/// A raised bed of grass and flowers, edged with trapdoors.
fn bed(m: &mut Model, x: [i32; 2], z: [i32; 2]) {
    const FLOWERS: [&str; 5] = [
        "minecraft:poppy",
        "minecraft:orange_tulip",
        "minecraft:oxeye_daisy",
        "minecraft:azure_bluet",
        "minecraft:fern",
    ];
    for bx in x[0]..=x[1] {
        for bz in z[0]..=z[1] {
            m.put(at(bx, DECK, bz), "minecraft:moss_block");
            m.put(at(bx, DECK + 1, bz), mix(at(bx, DECK + 1, bz), &FLOWERS));
        }
    }
    for bx in x[0]..=x[1] {
        m.put(
            at(bx, DECK + 1, z[0] - 1),
            &trapdoor("spruce", "north", false, true),
        );
        m.put(
            at(bx, DECK + 1, z[1] + 1),
            &trapdoor("spruce", "south", false, true),
        );
    }
    for bz in z[0]..=z[1] {
        m.put(
            at(x[0] - 1, DECK + 1, bz),
            &trapdoor("spruce", "west", false, true),
        );
        m.put(
            at(x[1] + 1, DECK + 1, bz),
            &trapdoor("spruce", "east", false, true),
        );
    }
}

fn bench(m: &mut Model, x: i32, z: i32, facing: &str) {
    for dx in -1..=1 {
        // The stairs' high side is the back of the seat.
        m.put(at(x + dx, DECK + 1, z), &stairs("spruce", facing, false));
    }
    for dx in [-2, 2] {
        m.put(
            at(x + dx, DECK + 1, z),
            &trapdoor("spruce", if dx < 0 { "west" } else { "east" }, false, true),
        );
    }
}

fn stall(m: &mut Model, x: i32, z: i32) -> Result<(), String> {
    // Reading inflates the file, so only a chunk that the stall reaches pays for it.
    if m.xs(x, x + 4).is_empty() || m.zs(z, z + 3).is_empty() {
        return Ok(());
    }
    let stall = Schematic::read(STALL).map_err(|e| e.to_string())?;
    for (p, state) in stall.blocks().filter(|(_, s)| *s != "minecraft:air") {
        m.put(at(x + p.x, DECK + 1 + p.y, z + p.z), state);
    }
    Ok(())
}

pub fn build(m: &mut Model) -> Result<(), String> {
    for (x, z, height, kind) in [
        (-12, -15, 6, "oak"),
        (-23, -15, 5, "azalea"),
        (-13, -27, 5, "oak"),
        (17, 25, 6, "azalea"),
        (-17, 24, 5, "oak"),
        (-24, 12, 5, "azalea"),
        (27, -8, 5, "oak"),
    ] {
        tree(m, x, z, height, kind);
    }
    bed(m, [-12, -9], [6, 8]);
    bed(m, [7, 9], [-9, -6]);
    bed(m, [-11, -9], [25, 26]);
    bed(m, [9, 11], [25, 26]);
    bed(m, [-19, -16], [-10, -8]);
    bed(m, [22, 25], [-5, -4]);
    bench(m, -9, -6, "north");
    bench(m, 9, 7, "south");
    bench(m, -9, 12, "south");
    stall(m, -23, -9)?;
    stall(m, -15, -22)?;
    stall(m, -14, 5)?;
    Ok(())
}
