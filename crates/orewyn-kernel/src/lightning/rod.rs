//! The lightning rod that a bolt came down on, powered also without `vanilla:redstone`.

use orewyn_shared::world::behaviour::{BlockLevel as _, BlockView as _, Pos};
use orewyn_shared::world::ticks::TickPriority;

use crate::kernel::blocks::write::Editor;

/// How long a struck rod gives power.
const PULSE_TICKS: u32 = 8;

/// Powers the rod at `pos`, if one is there that nothing has powered yet, and schedules the
/// tick that ends its pulse, which is for whoever claims `scheduled-tick` of the rod.
pub(super) fn power(editor: &mut Editor<'_>, pos: Pos) {
    let Some((state, support)) = unpowered(editor, pos) else {
        return;
    };
    editor.set(pos, state, true);
    // The block that the rod stands on passes its signal on.
    let block = editor.chunks.block_of(state);
    editor.update_neighbours(support, block, None);
    editor
        .chunks
        .schedule_tick(pos, PULSE_TICKS, TickPriority::Normal);
}

/// The powered state of an unpowered rod at `pos`, and the block that it stands on.
fn unpowered(editor: &Editor<'_>, pos: Pos) -> Option<(u32, Pos)> {
    let state = editor.chunks.state(pos)?;
    let registry = editor.chunks.registry()?;
    let name = registry.block_name(state)?;
    let old = registry.state(state)?;
    if !name.ends_with("lightning_rod") || !old.pairs().any(|p| p == ("powered", "false")) {
        return None;
    }
    let pairs: Vec<(&str, &str)> = old
        .pairs()
        .map(|(key, value)| (key, if key == "powered" { "true" } else { value }))
        .collect();
    let [x, y, z] = pos;
    let support = match old.pairs().find(|(key, _)| *key == "facing")?.1 {
        "east" => [x - 1, y, z],
        "west" => [x + 1, y, z],
        "south" => [x, y, z - 1],
        "north" => [x, y, z + 1],
        "down" => [x, y + 1, z],
        _ => [x, y - 1, z],
    };
    Some((registry.state_id(name, &pairs)?, support))
}
