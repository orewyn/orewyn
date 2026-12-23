//! Block states with properties, and small things the builders share.

use alloc::format;
use alloc::string::String;

use orewyn::satchel::geom::BlockPos;

use super::model::Model;

pub const CHAIN: &str = "minecraft:iron_chain[axis=y,waterlogged=false]";
pub const LANTERN: &str = "minecraft:lantern[hanging=false,waterlogged=false]";
pub const HANGING: &str = "minecraft:lantern[hanging=true,waterlogged=false]";

pub fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// A fixed scramble of a position, so that every run builds the same island.
pub fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mixed = x
        .cast_unsigned()
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.cast_unsigned().wrapping_mul(0x85EB_CA77))
        .wrapping_add(z.cast_unsigned().wrapping_mul(0xC2B2_AE3D));
    (mixed ^ (mixed >> 15)).wrapping_mul(0x2545_F491) >> 8
}

/// One of `choices`, picked by the position.
pub fn mix<'a>(p: BlockPos, choices: &[&'a str]) -> &'a str {
    let n = u32::try_from(choices.len()).unwrap_or(1).max(1);
    let i = usize::try_from(hash(p.x, p.y, p.z) % n).unwrap_or(0);
    choices.get(i).copied().unwrap_or("minecraft:stone")
}

/// Stairs whose high side is towards `facing`.
pub fn stairs(material: &str, facing: &str, top: bool) -> String {
    let half = if top { "top" } else { "bottom" };
    format!(
        "minecraft:{material}_stairs[facing={facing},half={half},shape=straight,waterlogged=false]"
    )
}

pub fn slab(material: &str, top: bool) -> String {
    let half = if top { "top" } else { "bottom" };
    format!("minecraft:{material}_slab[type={half},waterlogged=false]")
}

pub fn trapdoor(material: &str, facing: &str, top: bool, open: bool) -> String {
    let half = if top { "top" } else { "bottom" };
    format!(
        "minecraft:{material}_trapdoor[facing={facing},half={half},open={open},powered=false,waterlogged=false]"
    )
}

pub fn leaves(kind: &str) -> String {
    format!("minecraft:{kind}_leaves[distance=7,persistent=true,waterlogged=false]")
}

pub fn log(kind: &str, axis: &str) -> String {
    format!("minecraft:{kind}_log[axis={axis}]")
}

/// A street lamp: a stone foot, a slim post and two lanterns on arms.
pub fn lamp_post(m: &mut Model, x: i32, y: i32, z: i32, along_x: bool) {
    m.put(at(x, y, z), "minecraft:polished_blackstone_wall");
    for dy in 1..=3 {
        m.put(at(x, y + dy, z), "minecraft:dark_oak_fence");
    }
    m.put(at(x, y + 4, z), "minecraft:waxed_cut_copper");
    m.put(at(x, y + 5, z), &slab("waxed_oxidized_cut_copper", false));
    let (dx, dz) = if along_x { (1, 0) } else { (0, 1) };
    for side in [-1, 1] {
        m.put(
            at(x + side * dx, y + 4, z + side * dz),
            "minecraft:dark_oak_fence",
        );
        m.put(at(x + side * dx, y + 3, z + side * dz), HANGING);
    }
}
