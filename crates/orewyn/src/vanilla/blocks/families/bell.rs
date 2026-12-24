//! Bells: on a floor or a ceiling, or between or beside walls.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

pub(crate) struct Bell;

/// The side that the bell hangs from.
fn holder(w: &World<'_>, state: State) -> Side {
    match w.prop(state, "attachment") {
        "floor" => Side::Down,
        "ceiling" => Side::Up,
        _ => look::parse(w.prop(state, "facing")),
    }
}

fn hung(w: &World<'_>, state: State, attachment: &str, facing: Side) -> State {
    let state = w.with(state, "attachment", attachment);
    w.with(state, "facing", look::name(facing))
}

impl Family for Bell {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let (w, block) = (&cx.w, cx.block()?);
        // The side of the bell that touches the clicked block.
        let toward = cx.face.opposite();
        let first = if look::vertical(cx.face) {
            let end = if cx.face == Side::Down {
                "ceiling"
            } else {
                "floor"
            };
            hung(w, block, end, cx.look())
        } else {
            let between = w.sturdy_at(cx.pos, toward) && w.sturdy_at(cx.pos, cx.face);
            let walls = if between {
                "double_wall"
            } else {
                "single_wall"
            };
            hung(w, block, walls, toward)
        };
        let below = if w.sturdy_at(cx.pos, Side::Down) {
            "floor"
        } else {
            "ceiling"
        };
        // A wall that does not hold leaves the floor, and then the ceiling.
        let second = (!look::vertical(cx.face)).then(|| w.with(first, "attachment", below));
        [Some(first), second]
            .into_iter()
            .flatten()
            .find(|s| self.survives(w, cx.pos, *s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let attachment = w.prop(state, "attachment");
        let held = holder(w, state);
        if side == held && attachment != "double_wall" && !self.survives(w, pos, state) {
            return w.data.air;
        }
        let facing = look::parse(w.prop(state, "facing"));
        if side != facing && side != facing.opposite() {
            return state;
        }
        // A bell between two walls loses one, and one beside a wall gains the other.
        if attachment == "double_wall" && !w.sturdy_at(pos, side) {
            return hung(w, state, "single_wall", side.opposite());
        }
        if attachment == "single_wall" && side == facing.opposite() && w.sturdy_at(pos, side) {
            return w.with(state, "attachment", "double_wall");
        }
        state
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        match holder(w, state) {
            Side::Up => w.center_sturdy(w.get(Side::Up.from(pos)), Side::Down),
            side => w.sturdy_at(pos, side),
        }
    }
}
