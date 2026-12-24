//! `forceload`: keeps chunks of the sender's world loaded, with vanilla's messages.

use orewyn_shared::world::ChunkPos;

use super::Source;
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::tickets::{Ticket, TicketKind};

/// The most chunks that one command takes.
const MOST: u64 = 256;
/// The farthest block of a world.
const EDGE: f64 = 30_000_000.0;

/// A block coordinate: a whole number, or `~` with an offset from `base`.
// ponytail: words, as in `worldborder`. Upgrade path: an argument kind for a column position,
// so the client checks them as they are typed.
fn block(word: &str, base: f64) -> Result<f64, String> {
    let number = |text: &str| text.parse::<f64>().ok().filter(|n| n.is_finite());
    let at = match word.strip_prefix('~') {
        Some("") => Some(base),
        Some(offset) => number(offset).map(|o| base + o),
        None => word.parse::<i32>().ok().map(f64::from),
    };
    let at = at
        .ok_or_else(|| format!("Invalid integer '{word}'"))?
        .floor();
    if at < -EDGE || at >= EDGE {
        return Err("That position is out of this world!".to_owned());
    }
    Ok(at)
}

fn shown(c: ChunkPos) -> String {
    format!("[{}, {}]", c.x, c.z)
}

/// The corners of the chunks from the column `from` to the column `to`, when there are not
/// too many.
fn area(st: &State, by: Source, i: &Invocation) -> Result<(ChunkPos, ChunkPos), String> {
    let [here_x, _, here_z] = st.position_of(by).block();
    let column = |x: &str, z: &str| -> Result<ChunkPos, String> {
        let (x, z) = (block(i.arg(x), here_x)?, block(i.arg(z), here_z)?);
        Ok(crate::kernel::chunks::chunk_of(x, z))
    };
    let from = column("x", "z")?;
    let to = if i.args.contains_key("x2") {
        column("x2", "z2")?
    } else {
        from
    };
    let low = ChunkPos {
        x: from.x.min(to.x),
        z: from.z.min(to.z),
    };
    let high = ChunkPos {
        x: from.x.max(to.x),
        z: from.z.max(to.z),
    };
    let count = (u64::from(high.x.abs_diff(low.x)) + 1) * (u64::from(high.z.abs_diff(low.z)) + 1);
    if count > MOST {
        return Err(format!(
            "Too many chunks in the specified area (maximum {MOST}, but specified {count})"
        ));
    }
    Ok((low, high))
}

/// Marks or unmarks an area, and says what changed.
fn change(st: &mut State, by: Source, i: &Invocation, add: bool) -> Result<String, String> {
    let (low, high) = area(st, by, i)?;
    let world = st.world_of_source(by);
    let chunks = st
        .chunks
        .get_mut(&world)
        .ok_or("This world has no chunks")?;
    let mut changed = Vec::new();
    for x in low.x..=high.x {
        for z in low.z..=high.z {
            let chunk = ChunkPos { x, z };
            if add && !chunks.kept.is_forced(chunk) {
                chunks.keep(Ticket {
                    kind: TicketKind::Forced,
                    chunk,
                    ticks_left: 0,
                });
                changed.push(chunk);
            } else if !add && chunks.release(chunk, TicketKind::Forced) {
                changed.push(chunk);
            }
        }
    }
    let (from, to) = (shown(low), shown(high));
    Ok(match (changed.as_slice(), add) {
        ([], true) => return Err("No chunks were marked for force loading".to_owned()),
        ([], false) => return Err("No chunks were removed from force loading".to_owned()),
        ([one], true) => format!("Marked chunk {} in {world} to be force loaded", shown(*one)),
        ([one], false) => format!(
            "Unmarked chunk {} in {world} for force loading",
            shown(*one)
        ),
        (all, true) => format!(
            "Marked {} chunks in {world} from {from} to {to} to be force loaded",
            all.len()
        ),
        (all, false) => format!(
            "Unmarked {} chunks in {world} from {from} to {to} for force loading",
            all.len()
        ),
    })
}

fn remove_all(st: &mut State, by: Source) -> Result<String, String> {
    let world = st.world_of_source(by);
    let chunks = st
        .chunks
        .get_mut(&world)
        .ok_or("This world has no chunks")?;
    for chunk in chunks.kept.forced() {
        chunks.release(chunk, TicketKind::Forced);
    }
    Ok(format!("Unmarked all force loaded chunks in {world}"))
}

/// Answers `query`, with a position or without.
fn query(st: &mut State, by: Source, i: &Invocation) -> Result<String, String> {
    let at = i.args.contains_key("x").then(|| area(st, by, i));
    let world = st.world_of_source(by);
    let kept = &st
        .chunks
        .get(&world)
        .ok_or("This world has no chunks")?
        .kept;
    if let Some(at) = at {
        let chunk = at?.0;
        let is = |not: &str| {
            format!(
                "Chunk at {} in {world} is {not}marked for force loading",
                shown(chunk)
            )
        };
        return if kept.is_forced(chunk) {
            Ok(is(""))
        } else {
            Err(is("not "))
        };
    }
    let forced: Vec<String> = kept.forced().into_iter().map(shown).collect();
    Ok(match forced.as_slice() {
        [] => format!("No force loaded chunks were found in {world}"),
        [one] => format!("A force loaded chunk was found in {world} at: {one}"),
        all => format!(
            "{} force loaded chunks were found in {world} at: {}",
            all.len(),
            all.join(", ")
        ),
    })
}

pub(super) fn forceload(st: &mut State, by: Source, i: &Invocation) {
    // The order of the syntaxes in the table.
    let (changes, outcome) = match i.syntax {
        0 | 1 => (true, change(st, by, i, true)),
        2 | 3 => (true, change(st, by, i, false)),
        4 => (true, remove_all(st, by)),
        _ => (false, query(st, by, i)),
    };
    match outcome {
        Ok(message) if changes => st.success(by, &message),
        Ok(message) => st.answer(by, &message),
        Err(message) => st.reply(by, &message),
    }
}
