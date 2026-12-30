//! `pregenerate`: generates a part of the sender's world before players go there.

use crate::kernel::pregen::control::{EDGE, square};
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use crate::model::pregen::Area;

use super::Source;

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
        return st.border_area(&by.world);
    }
    let radius = i.arg("radius").parse::<u32>().unwrap_or(0);
    let (x, z) = if i.syntax == 1 {
        let [x, _, z] = by.position;
        (column(i.arg("x"), x)?, column(i.arg("z"), z)?)
    } else {
        st.spawn_column(&by.world)
    };
    Ok(square(x, z, radius))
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
    let world = &by.world;
    // The order of the syntaxes in the table.
    let outcome = match i.syntax {
        0..=2 => area(st, by, i).and_then(|area| st.start_pregeneration(world, area)),
        3 => st.pause_pregeneration(world),
        4 => st.resume_pregeneration(world),
        5 => st.cancel_pregeneration(world),
        _ => {
            let status = status(st, by);
            return st.answer(by, &status);
        }
    };
    match outcome {
        Ok(message) => st.success(by, &message),
        Err(why) => st.reply(by, &why),
    }
}
