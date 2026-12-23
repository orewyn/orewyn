//! Text written in blocks with `orewyn::satchel::blocktext` and placed with `set_blocks`: the
//! seconds to the next airship on the dock's clock, and on the floating billboard a greeting
//! that is drawn again in another language every few seconds.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use orewyn::satchel::blocktext::{Font, Spacing};
use orewyn::satchel::geom::{BlockPos, Facing};
use orewyn::satchel::shapes::{self, Fill};
use orewyn::prelude::*;

use crate::layout::{CLOCK, CLOCK_WIDTH, GREETING, GREETING_WIDTH};

/// The greetings, each with the block that its letters are made of.
const GREETINGS: [(&str, &str); 9] = [
    ("Hello", "minecraft:sea_lantern"),
    ("Bonjour", "minecraft:ochre_froglight[axis=y]"),
    ("Hola", "minecraft:shroomlight"),
    ("Ciao", "minecraft:verdant_froglight[axis=y]"),
    ("Hallo", "minecraft:glowstone"),
    ("Olá", "minecraft:pearlescent_froglight[axis=y]"),
    ("Hej", "minecraft:ochre_froglight[axis=y]"),
    ("Salut", "minecraft:verdant_froglight[axis=y]"),
    ("Ahoj", "minecraft:shroomlight"),
];

/// Sets each position to `lit` or, where the value is false, to `dark`.
fn write(
    ctx: &mut Ctx,
    world: WorldHandle,
    blocks: BTreeMap<BlockPos, bool>,
    lit: &str,
    dark: &str,
) {
    let (Ok(lit), Ok(dark)) = (ctx.block_state(lit), ctx.block_state(dark)) else {
        return;
    };
    let writes: Vec<([i32; 3], BlockState)> = blocks
        .into_iter()
        .map(|(p, on)| ([p.x, p.y, p.z], if on { lit } else { dark }))
        .collect();
    let _ = ctx.set_blocks(world, &writes, false);
}

/// A board between two corners with text on it: false for the board, true for a letter.
fn lettered(
    board: [BlockPos; 2],
    text: &str,
    top_left: BlockPos,
    facing: Facing,
    spacing: Spacing,
) -> BTreeMap<BlockPos, bool> {
    let background = shapes::cuboid(board[0], board[1], Fill::Solid).unwrap_or_default();
    let letters = Font::classic().render(text, top_left, facing, 1, spacing);
    let mut blocks: BTreeMap<BlockPos, bool> = background.into_iter().map(|p| (p, false)).collect();
    blocks.extend(letters.unwrap_or_default().into_iter().map(|p| (p, true)));
    blocks
}

/// The countdown on the dock's clock.
pub fn countdown(ctx: &mut Ctx, world: WorldHandle, seconds: u64) {
    let low_right = CLOCK.offset(0, -7, 1 - CLOCK_WIDTH);
    let blocks = lettered(
        [CLOCK, low_right],
        &format!("{seconds:02}"),
        CLOCK,
        Facing::East,
        Spacing::Fixed,
    );
    write(
        ctx,
        world,
        blocks,
        "minecraft:sea_lantern",
        "minecraft:deepslate_tiles",
    );
}

/// The greeting number `turn`, in the middle of the billboard. The reader looks south, so
/// their left is the east, and the text faces north.
pub fn greet(ctx: &mut Ctx, world: WorldHandle, turn: u64) {
    let index = usize::try_from(turn).unwrap_or(0) % GREETINGS.len();
    let Some((text, lit)) = GREETINGS.get(index) else {
        return;
    };
    let width = Font::classic()
        .width(text, Spacing::Proportional)
        .unwrap_or(0);
    let width = i32::try_from(width).unwrap_or(0).min(GREETING_WIDTH);
    let half = GREETING_WIDTH / 2;
    let blocks = lettered(
        [
            GREETING.offset(half - 1, 0, 0),
            GREETING.offset(-half, -7, 0),
        ],
        text,
        GREETING.offset(width - width / 2 - 1, 0, 0),
        Facing::North,
        Spacing::Proportional,
    );
    write(ctx, world, blocks, lit, "minecraft:air");
}
