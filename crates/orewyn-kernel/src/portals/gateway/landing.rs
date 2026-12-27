//! Where a traveller through an end gateway comes out.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::chunks::WorldChunks;

/// How far around its exit a gateway looks for the block to set a traveller on.
const SEARCH: i32 = 5;

/// Where a traveller through a gateway with this exit comes out.
pub(crate) fn exit_position(chunks: &WorldChunks, exit: Pos, exact: bool) -> [f64; 3] {
    let [x, y, z] = if exact { exit } else { landing(chunks, exit) };
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The block above the highest full block near `exit`, bedrock and the column of the exit
/// itself aside.
fn landing(chunks: &WorldChunks, [x, y, z]: Pos) -> Pos {
    let dimension = chunks.dimension();
    let top = dimension
        .min_y
        .saturating_add(dimension.height)
        .saturating_sub(1);
    let full = |pos: Pos| {
        chunks
            .state(pos)
            .and_then(|s| chunks.traits(s))
            .is_some_and(|t| t.full_cube)
            && chunks.block_name_at(pos) != Some("minecraft:bedrock")
    };
    let mut tallest: Option<Pos> = None;
    for dx in -SEARCH..=SEARCH {
        for dz in -SEARCH..=SEARCH {
            if (dx, dz) == (0, 0) {
                continue;
            }
            let above = tallest.map_or(dimension.min_y, |t| t[1]);
            let column = (above.saturating_add(1)..=top).rev();
            let mut found = column.map(|y| [x.saturating_add(dx), y, z.saturating_add(dz)]);
            tallest = found.find(|p| full(*p)).or(tallest);
        }
    }
    let [x, y, z] = tallest.unwrap_or_else(|| [x, y.saturating_add(2), z]);
    [x, y.saturating_add(1), z]
}
