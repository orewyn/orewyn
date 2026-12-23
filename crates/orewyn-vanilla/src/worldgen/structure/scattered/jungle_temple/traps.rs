//! The basement: the two tripwire traps with their dispensers, the chests and the lever puzzle.

use super::super::super::coded::Painter;
use super::Mossy;

const CHEST_LOOT: &str = "minecraft:chests/jungle_temple";
const DISPENSER_LOOT: &str = "minecraft:chests/jungle_temple_dispenser";
const WIRE_NS: &str = "redstone_wire[north=side,south=side]";
const WIRE_EW: &str = "redstone_wire[east=side,west=side]";

pub(super) fn build(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    cellar(p, stone);
    first_trap(p);
    second_trap(p);
    rubble(p, stone);
    puzzle(p, stone);
}

fn cellar(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    p.air([1, -3, 12], [10, -1, 13]);
    p.air([1, -3, 1], [3, -1, 13]);
    p.air([1, -3, 1], [9, -1, 5]);
    for z in (1..=13).step_by(2) {
        p.select([1, -3, z], [1, -2, z], stone);
    }
    for z in (2..=12).step_by(2) {
        p.select([1, -1, z], [3, -1, z], stone);
    }
    p.select([2, -2, 1], [5, -2, 1], stone);
    p.select([7, -2, 1], [9, -2, 1], stone);
    p.select([6, -3, 1], [6, -3, 1], stone);
    p.select([6, -1, 1], [6, -1, 1], stone);
}

/// The trap across the corridor, with the dispenser behind vines.
fn first_trap(p: &mut Painter<'_, '_>) {
    p.set([1, -3, 8], "tripwire_hook[facing=east,attached=true]");
    p.set([4, -3, 8], "tripwire_hook[facing=west,attached=true]");
    p.sets(
        "tripwire[east=true,west=true,attached=true]",
        &[[2, -3, 8], [3, -3, 8]],
    );
    for z in (2..=7).rev() {
        p.set([5, -3, z], WIRE_NS);
    }
    p.set([5, -3, 1], "redstone_wire[north=side,west=side]");
    p.set([4, -3, 1], WIRE_EW);
    p.set([3, -3, 1], "mossy_cobblestone");
    p.dispenser([3, -2, 1], "north", DISPENSER_LOOT);
    p.set([3, -2, 2], "vine[south=true]");
}

/// The trap before the main chest.
fn second_trap(p: &mut Painter<'_, '_>) {
    p.set([7, -3, 1], "tripwire_hook[facing=north,attached=true]");
    p.set([7, -3, 5], "tripwire_hook[facing=south,attached=true]");
    p.sets(
        "tripwire[north=true,south=true,attached=true]",
        &[[7, -3, 2], [7, -3, 3], [7, -3, 4]],
    );
    p.set([8, -3, 6], WIRE_EW);
    p.set([9, -3, 6], "redstone_wire[west=side,south=side]");
    p.set([9, -3, 5], "redstone_wire[north=side,south=up]");
    p.set([9, -3, 4], "mossy_cobblestone");
    p.set([9, -2, 4], WIRE_NS);
    p.dispenser([9, -2, 3], "west", DISPENSER_LOOT);
    p.sets("vine[east=true]", &[[8, -1, 3], [8, -2, 3]]);
    p.chest([8, -3, 3], CHEST_LOOT);
}

fn rubble(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    p.sets(
        "mossy_cobblestone",
        &[
            [9, -3, 2],
            [8, -3, 1],
            [4, -3, 5],
            [5, -2, 5],
            [5, -1, 5],
            [6, -3, 5],
            [7, -2, 5],
            [7, -1, 5],
            [8, -3, 5],
        ],
    );
    p.select([9, -1, 1], [9, -1, 5], stone);
}

/// The levers and the pistons that hide the second chest.
fn puzzle(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    p.air([8, -3, 8], [10, -1, 10]);
    p.sets(
        "chiseled_stone_bricks",
        &[[8, -2, 11], [9, -2, 11], [10, -2, 11]],
    );
    p.sets(
        "lever[facing=north,face=wall]",
        &[[8, -2, 12], [9, -2, 12], [10, -2, 12]],
    );
    p.select([8, -3, 8], [8, -3, 10], stone);
    p.select([10, -3, 8], [10, -3, 10], stone);
    p.set([10, -2, 9], "mossy_cobblestone");
    p.sets(WIRE_NS, &[[8, -2, 9], [8, -2, 10]]);
    p.set(
        [10, -1, 9],
        "redstone_wire[north=side,south=side,east=side,west=side]",
    );
    p.set([9, -2, 8], "sticky_piston[facing=up]");
    p.sets("sticky_piston[facing=west]", &[[10, -2, 8], [10, -1, 8]]);
    p.set([10, -2, 10], "repeater[facing=north]");
    p.chest([9, -3, 10], CHEST_LOOT);
}
