//! Joins fences, panes, bars and walls to their neighbours. A generator writes block states as
//! they are stored, so without this every fence would stand as a lone post.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::satchel::geom::BlockPos;

use super::model::Model;

const SIDES: [(&str, i32, i32); 4] = [
    ("east", 1, 0),
    ("north", 0, -1),
    ("south", 0, 1),
    ("west", -1, 0),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fence,
    Pane,
    Wall,
}

fn kind(name: &str) -> Option<Kind> {
    if name.ends_with("_fence") {
        Some(Kind::Fence)
    } else if name.ends_with("_pane") || name.ends_with("iron_bars") {
        Some(Kind::Pane)
    } else if name.ends_with("_wall") {
        Some(Kind::Wall)
    } else {
        None
    }
}

/// Whether a block fills its whole face, so that a fence reaches to it.
fn full(name: &str) -> bool {
    let partial = [
        "stairs", "slab", "lantern[", "chain", "leaves", "door", "lectern", "bell", "campfire",
        "rod", "candle", "carpet", "flower", "roots", "bars", "pane", "fence", "wall", "air",
        "pot", "button",
    ];
    !partial.iter().any(|p| name.contains(p))
}

fn state(model: &Model, at: BlockPos, name: &str, of: Kind) -> String {
    let joined: Vec<bool> = SIDES
        .iter()
        .map(|(_, dx, dz)| {
            model
                .get(at.offset(*dx, 0, *dz))
                .is_some_and(|n| kind(n) == Some(of) || full(n))
        })
        .collect();
    let [east, north, south, west] = [joined[0], joined[1], joined[2], joined[3]];
    if of == Kind::Wall {
        let low = |on| if on { "low" } else { "none" };
        let straight = (east && west && !north && !south) || (north && south && !east && !west);
        let up = !straight || model.get(at.offset(0, 1, 0)).is_some();
        format!(
            "{name}[east={},north={},south={},up={up},waterlogged=false,west={}]",
            low(east),
            low(north),
            low(south),
            low(west)
        )
    } else {
        format!("{name}[east={east},north={north},south={south},waterlogged=false,west={west}]")
    }
}

/// Rewrites every fence, pane, bar and wall that was put without properties.
pub fn join(model: &mut Model) {
    let found: Vec<(BlockPos, String, Kind)> = model
        .all()
        .filter_map(|(p, name)| kind(name).map(|k| (p, String::from(name), k)))
        .collect();
    let states: Vec<(BlockPos, String)> = found
        .iter()
        .map(|(p, name, k)| (*p, state(model, *p, name, *k)))
        .collect();
    for (p, state) in states {
        model.put(p, &state);
    }
}
