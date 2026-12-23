//! `monster_room`: the dungeon with its spawner and chests.

use loam_world::{Compound, Tag};

use super::Ctx;
use crate::worldgen::features::predicate::Dir;
use crate::worldgen::features::region::Region;
use crate::worldgen::features::registry::{State, flag};
use crate::worldgen::random::RandomSource;

fn solid(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    region.has(x, y, z, flag::SOLID)
}

fn air(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    region.is_air(x, y, z)
}

fn state_of(ctx: &Ctx, name: &str) -> State {
    ctx.region.shared.registry.default_state(name).unwrap_or(0)
}

fn name_is(ctx: &Ctx, [x, y, z]: [i32; 3], name: &str) -> bool {
    ctx.region.shared.registry.name(ctx.region.get(x, y, z)) == name
}

/// `safeSetBlock` with the `features_cannot_replace` tag.
fn safe_set(ctx: &mut Ctx, [x, y, z]: [i32; 3], state: State) {
    let old = ctx.region.get(x, y, z);
    let shared = &ctx.region.shared;
    if !shared.blocks.contains(
        "minecraft:features_cannot_replace",
        shared.registry.name(old),
    ) {
        ctx.region.set(x, y, z, state);
    }
}

/// What a dungeon spawner spawns, the zombie twice as often.
const MOBS: [&str; 4] = [
    "minecraft:skeleton",
    "minecraft:zombie",
    "minecraft:zombie",
    "minecraft:spider",
];

/// `BaseSpawner.setEntityId`.
fn set_spawner_mob(region: &mut Region, [x, y, z]: [i32; 3], mob: &str) {
    if let Some(entity) = region.block_entity_mut(x, y, z) {
        let id = Compound::from([("id".into(), Tag::String(mob.into()))]);
        let data = Compound::from([("entity".into(), Tag::Compound(id))]);
        entity.insert("SpawnData".into(), Tag::Compound(data));
    }
}

/// The half widths of the room in x and z.
#[derive(Clone, Copy)]
struct Size {
    x: i32,
    z: i32,
}

/// `MonsterRoomFeature.place`.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let x = ctx.random.next_int_bounded(2) + 2;
    let z = ctx.random.next_int_bounded(2) + 2;
    let size = Size { x, z };
    if !(1..=5).contains(&holes(ctx, origin, size).unwrap_or(0)) {
        return false;
    }
    walls(ctx, origin, size);
    for _ in 0..2 {
        chest(ctx, origin, size);
    }
    let spawner = state_of(ctx, "minecraft:spawner");
    safe_set(ctx, origin, spawner);
    let mob = MOBS[ctx.random.next_int_bounded(4) as usize];
    set_spawner_mob(ctx.region, origin, mob);
    true
}

/// The openings at floor level, or nothing when the floor or ceiling is not solid.
fn holes(ctx: &Ctx, origin: [i32; 3], size: Size) -> Option<i32> {
    let mut count = 0;
    for dx in -size.x - 1..=size.x + 1 {
        for dy in -1..=4 {
            for dz in -size.z - 1..=size.z + 1 {
                let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                if (dy == -1 || dy == 4) && !solid(ctx.region, pos) {
                    return None;
                }
                let edge = dx.abs() == size.x + 1 || dz.abs() == size.z + 1;
                if edge && dy == 0 && air(ctx.region, pos) && air(ctx.region, Dir::Up.from(pos)) {
                    count += 1;
                }
            }
        }
    }
    Some(count)
}

fn walls(ctx: &mut Ctx, origin: [i32; 3], size: Size) {
    let cave_air = state_of(ctx, "minecraft:cave_air");
    let cobble = state_of(ctx, "minecraft:cobblestone");
    let mossy = state_of(ctx, "minecraft:mossy_cobblestone");
    for dx in -size.x - 1..=size.x + 1 {
        for dy in (-1..=3).rev() {
            for dz in -size.z - 1..=size.z + 1 {
                let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                let edge = dx.abs() == size.x + 1 || dz.abs() == size.z + 1 || dy == -1;
                let keep = name_is(ctx, pos, "minecraft:chest");
                if !edge {
                    if !keep && !name_is(ctx, pos, "minecraft:spawner") {
                        safe_set(ctx, pos, cave_air);
                    }
                } else if pos[1] >= ctx.region.min_y() && !solid(ctx.region, Dir::Down.from(pos)) {
                    ctx.region.set(pos[0], pos[1], pos[2], cave_air);
                } else if solid(ctx.region, pos) && !keep {
                    let moss = dy == -1 && ctx.random.next_int_bounded(4) != 0;
                    safe_set(ctx, pos, if moss { mossy } else { cobble });
                }
            }
        }
    }
}

/// Up to three tries for a chest against exactly one wall.
fn chest(ctx: &mut Ctx, origin: [i32; 3], size: Size) {
    for _ in 0..3 {
        let x = origin[0] + ctx.random.next_int_bounded(size.x * 2 + 1) - size.x;
        let z = origin[2] + ctx.random.next_int_bounded(size.z * 2 + 1) - size.z;
        let pos = [x, origin[1], z];
        if !air(ctx.region, pos) {
            continue;
        }
        let walls = Dir::HORIZONTAL
            .iter()
            .filter(|d| solid(ctx.region, d.from(pos)))
            .count();
        if walls != 1 {
            continue;
        }
        let state = reorient(ctx, pos);
        safe_set(ctx, pos, state);
        if name_is(ctx, pos, "minecraft:chest") {
            let seed = ctx.random.next_long();
            ctx.region
                .set_loot(pos, "minecraft:chests/simple_dungeon", seed);
        }
        return;
    }
}

/// `StructurePiece.reorient`: a chest that faces away from the wall.
pub(crate) fn reorient(ctx: &Ctx, pos: [i32; 3]) -> State {
    let chest = state_of(ctx, "minecraft:chest");
    let opaque = |d: Dir| {
        let [x, y, z] = d.from(pos);
        ctx.region.has(x, y, z, flag::SOLID_RENDER)
    };
    let mut neighbour = None;
    for dir in Dir::HORIZONTAL {
        if name_is(ctx, dir.from(pos), "minecraft:chest") {
            return chest;
        }
        if opaque(dir) {
            if neighbour.is_some() {
                neighbour = None;
                break;
            }
            neighbour = Some(dir);
        }
    }
    let facing = neighbour.map_or_else(
        || {
            // The default facing is north.
            let mut facing = Dir::North;
            if opaque(facing) {
                facing = facing.opposite();
            }
            if opaque(facing) {
                facing = clockwise(facing);
            }
            if opaque(facing) {
                facing = facing.opposite();
            }
            facing
        },
        Dir::opposite,
    );
    ctx.region
        .shared
        .registry
        .with(chest, "facing", facing.name())
}

fn clockwise(dir: Dir) -> Dir {
    match dir {
        Dir::North => Dir::East,
        Dir::East => Dir::South,
        Dir::South => Dir::West,
        _ => Dir::North,
    }
}
