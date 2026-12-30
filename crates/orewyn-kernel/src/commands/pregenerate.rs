//! `pregenerate`: generates a part of the sender's world before players go there.

use crate::kernel::chunks::chunk_of;
use crate::kernel::pregen::Active;
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::pregen::{Area, Run};

use super::Source;

/// The farthest block of a world.
const EDGE: f64 = 30_000_000.0;

/// The chunks of the square that reaches `radius` blocks from a column.
fn square(x: f64, z: f64, radius: f64) -> Area {
    let low = chunk_of(x - radius, z - radius);
    let high = chunk_of(x + radius, z + radius);
    Area {
        min: (low.x, low.z),
        max: (high.x, high.z),
    }
}

/// The column that a word names: a block, or `~` with an offset from `base`.
fn column(word: &str, base: f64) -> Result<f64, String> {
    let number = |t: &str| t.parse::<f64>().ok().filter(|n| n.is_finite());
    let at = match word.strip_prefix('~') {
        Some("") => Some(base),
        Some(offset) => number(offset).map(|o| base + o),
        None => number(word),
    };
    let at = at.ok_or_else(|| format!("Invalid double '{word}'"))?;
    if at.abs() > EDGE {
        return Err("That position is out of this world!".to_owned());
    }
    Ok(at)
}

/// The area that a `start` names.
fn area(st: &mut State, by: &Source, i: &Invocation) -> Result<Area, String> {
    // `start border`
    if i.syntax == 2 {
        let edge = st.border_of(&by.world).bounds();
        if edge.max_x - edge.min_x > 1_000_000.0 {
            return Err("The world border is too wide: set it first".to_owned());
        }
        let low = chunk_of(edge.min_x, edge.min_z);
        // The east and south edges are outside.
        let high = chunk_of(edge.max_x - 0.5, edge.max_z - 0.5);
        return Ok(Area {
            min: (low.x, low.z),
            max: (high.x, high.z),
        });
    }
    let radius = f64::from(i.arg("radius").parse::<u32>().unwrap_or(0));
    let (x, z) = if i.syntax == 1 {
        let [x, _, z] = by.position;
        (column(i.arg("x"), x)?, column(i.arg("z"), z)?)
    } else {
        let spawn = st.worlds.row(&by.world).map(|row| row.spawn.into());
        let [x, _, z]: [f64; 3] = spawn.unwrap_or_default();
        (x, z)
    };
    Ok(square(x, z, radius))
}

fn start(st: &mut State, by: &Source, i: &Invocation) -> Result<String, String> {
    let world = by.world.clone();
    if !st
        .chunks
        .get(&world)
        .is_some_and(crate::kernel::chunks::WorldChunks::keeps_generated)
    {
        return Err(format!(
            "{world} is not saved, so there is nothing to pregenerate"
        ));
    }
    let running = st.pregeneration.all.get(&world);
    if running.is_some_and(|a| !a.finished()) {
        return Err(format!(
            "{world} is being pregenerated already: cancel that run first"
        ));
    }
    let area = area(st, by, i)?;
    let run = Run {
        area,
        saved: 0,
        paused: false,
    };
    st.pregeneration
        .all
        .insert(world.clone(), Active::new(run, st.events.clock()));
    Ok(format!("Pregenerating {} chunks of {world}", area.count()))
}

/// `pause`, `resume` and `cancel`.
fn steer(st: &mut State, by: &Source, syntax: usize) -> Result<String, String> {
    let world = by.world.clone();
    let none = || format!("{world} is not being pregenerated");
    let active = st.pregeneration.all.get_mut(&world).ok_or_else(none)?;
    let chunks = st.chunks.get_mut(&world).ok_or_else(none)?;
    match syntax {
        3 if active.run.paused => Err("The run is paused already".to_owned()),
        3 => {
            active.withdraw(chunks);
            active.run.paused = true;
            Ok(format!("Paused at {}", active.progress()))
        }
        4 if !active.run.paused => Err("The run is not paused".to_owned()),
        4 => {
            active.resumed();
            Ok(format!("Resumed at {}", active.progress()))
        }
        _ => {
            active.withdraw(chunks);
            let at = active.progress();
            st.pregeneration.all.remove(&world);
            Ok(format!("Cancelled at {at}"))
        }
    }
}

fn status(st: &State, by: &Source) -> String {
    let world = &by.world;
    match st.pregeneration.all.get(world) {
        None => format!("{world} is not being pregenerated"),
        Some(a) if a.finished() => format!("Finished pregenerating {world}: {}", a.progress()),
        Some(a) if a.run.paused => format!("Paused pregenerating {world}: {}", a.progress()),
        Some(a) => format!("Pregenerating {world}: {}", a.progress()),
    }
}

pub(super) fn pregenerate(st: &mut State, by: &Source, i: &Invocation) {
    // The order of the syntaxes in the table.
    let outcome = match i.syntax {
        0..=2 => start(st, by, i),
        3..=5 => steer(st, by, i.syntax),
        _ => {
            let status = status(st, by);
            return st.answer(by, &status);
        }
    };
    match outcome {
        Ok(message) => {
            st.save_runs();
            st.success(by, &message);
        }
        Err(why) => st.reply(by, &why),
    }
}
