//! Blocks with a standing and a wall form: torches, signs, banners, heads and coral fans.

use crate::vanilla::worldgen::features::{State, flag};
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// Whether the block is the wall form of its item: it turns by `facing` and stands on a side.
pub(super) fn on_wall(w: &World<'_>, state: State) -> bool {
    !w.prop(state, "facing").is_empty()
}

/// The rotation in sixteenths of a turn that faces `yaw`.
pub(super) fn rotation(yaw: f32) -> String {
    let turns = f64::from(yaw) * 16.0 / 360.0 + 0.5;
    format!("{}", turns.floor().rem_euclid(16.0))
}

/// Tries the standing and the wall form for each side the player looks at, and takes the first
/// that can stay.
fn standing_or_wall(
    family: &dyn Family,
    cx: &Place<'_>,
    standing_side: Side,
    // How far from the player's yaw the standing form turns: half a turn to face the player.
    turned: f32,
) -> Option<Vec<(Pos, State)>> {
    for side in cx.nearest() {
        if side == standing_side.opposite() {
            continue;
        }
        let state = if side == standing_side {
            let state = cx.block()?;
            cx.w.with(state, "rotation", &rotation(cx.yaw + turned))
        } else if side.opposite() == Side::Down || side == Side::Down {
            continue;
        } else {
            let wall = cx.state_of(cx.blocks.get(1)?, cx.pos)?;
            cx.w.with(wall, "facing", look::name(side.opposite()))
        };
        if family.survives(&cx.w, cx.pos, state) {
            return Some(vec![(cx.pos, state)]);
        }
    }
    None
}

/// The side that holds a standing or wall block.
fn support(w: &World<'_>, state: State) -> Side {
    if on_wall(w, state) {
        look::parse(w.prop(state, "facing")).opposite()
    } else {
        Side::Down
    }
}

macro_rules! standing_and_wall {
    ($name:ident, $turned:literal, $holds:expr) => {
        pub(crate) struct $name;

        impl Family for $name {
            fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
                standing_or_wall(self, cx, Side::Down, $turned)
            }

            fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
                if side == support(w, state) && !self.survives(w, pos, state) {
                    w.data.air
                } else {
                    state
                }
            }

            fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
                let side = support(w, state);
                let holder = w.get(side.from(pos));
                let holds: fn(&World<'_>, State, Side) -> bool = $holds;
                holds(w, holder, side)
            }
        }
    };
}

standing_and_wall!(Torch, 180.0, |w, holder, side| if side == Side::Down {
    w.center_sturdy(holder, Side::Up)
} else {
    w.sturdy(holder, side.opposite())
});
standing_and_wall!(Sign, 180.0, |w, holder, _| w.flag(holder, flag::SOLID));
standing_and_wall!(CoralFan, 180.0, |w, holder, side| w
    .sturdy(holder, side.opposite()));
standing_and_wall!(Skull, 0.0, |_, _, _| true);
