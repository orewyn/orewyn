//! Blocks that turn in their own way.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::families::falling;
use crate::vanilla::blocks::level::World;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::look;

fn turned(cx: &Place<'_>, toward: Side) -> Option<Vec<(Pos, State)>> {
    let state = cx.w.with(cx.block()?, "facing", look::name(toward));
    Some(vec![(cx.pos, state)])
}

/// End rods, lightning rods, crystals and shulker boxes face out of the clicked side.
pub(crate) struct Clicked;

impl Family for Clicked {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        turned(cx, cx.face)
    }
}

/// A hopper's spout goes into the clicked block, or down.
pub(crate) struct Hopper;

impl Family for Hopper {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let into = cx.face.opposite();
        turned(cx, if into == Side::Up { Side::Down } else { into })
    }
}

/// An observer watches what the player looks at.
pub(crate) struct Observer;

impl Family for Observer {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let [first, ..] = look::nearest(cx.yaw, cx.pitch);
        turned(cx, first)
    }
}

/// A crafter faces the player, with its top up, or toward where the player looks when it
/// faces up or down.
pub(crate) struct Crafter;

impl Family for Crafter {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let [first, ..] = look::nearest(cx.yaw, cx.pitch);
        let front = first.opposite();
        let top = match front {
            Side::Down => look::horizontal(cx.yaw).opposite(),
            Side::Up => look::horizontal(cx.yaw),
            _ => Side::Up,
        };
        let value = format!("{}_{}", look::name(front), look::name(top));
        let state = cx.w.with(cx.block()?, "orientation", &value);
        Some(vec![(cx.pos, state)])
    }
}

/// A jigsaw faces out of the clicked face. Its top is up, or away from where the player
/// looks when it faces up or down.
pub(crate) struct Jigsaw;

impl Family for Jigsaw {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let top = match cx.face {
            Side::Up | Side::Down => look::horizontal(cx.yaw).opposite(),
            _ => Side::Up,
        };
        let value = format!("{}_{}", look::name(cx.face), look::name(top));
        let state = cx.w.with(cx.block()?, "orientation", &value);
        Some(vec![(cx.pos, state)])
    }
}

/// A piston faces the player, up and down included.
pub(crate) struct Piston;

impl Family for Piston {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let [first, ..] = look::nearest(cx.yaw, cx.pitch);
        turned(cx, first.opposite())
    }
}

pub(crate) struct Anvil;

impl Family for Anvil {
    fn tick_after_update(&self, _: &World<'_>, _: Pos, _: State) -> Option<(u32, TickPriority)> {
        Some((2, TickPriority::Normal))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        falling::fall_if_free(w, pos)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        turned(cx, look::clockwise(cx.look()))
    }
}
