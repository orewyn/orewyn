//! `worldborder`: asks and sets the border of the sender's world, with vanilla's messages.

use crate::model::command::Invocation;
use orewyn_shared::world::Vec3;
use orewyn_shared::world::border::{Border, MAX_CENTER, MAX_SIZE};

use super::Source;
use crate::kernel::tick::State;

// ponytail: the numbers and times are words, which the grammar does not type. Upgrade path:
// argument kinds for them and for a column position, so the client checks them as it is typed.

/// The number of a word.
fn number(word: &str) -> Result<f64, String> {
    word.parse()
        .ok()
        .filter(|n: &f64| n.is_finite())
        .ok_or_else(|| format!("Invalid double '{word}'"))
}

/// A time in ticks, as vanilla writes it: `30`, `30t`, `1.5s` or `1d`.
pub(super) fn ticks(word: &str) -> Result<i64, String> {
    let (value, unit) = match word.char_indices().next_back() {
        Some((at, unit @ ('t' | 's' | 'd'))) => (word.split_at(at).0, Some(unit)),
        _ => (word, None),
    };
    let factor = match unit {
        Some('s') => 20.0,
        Some('d') => 24_000.0,
        _ => 1.0,
    };
    let ticks = (number(value)? * factor).round();
    if ticks < 0.0 {
        return Err("The tick count must not be negative".to_owned());
    }
    #[expect(clippy::cast_possible_truncation, reason = "clamped first")]
    let ticks = ticks.min(f64::from(i32::MAX)) as i64;
    Ok(ticks)
}

/// A coordinate of the centre: `~` counts from `base`, and a whole number means the middle
/// of its block.
fn coordinate(word: &str, base: f64) -> Result<f64, String> {
    match word.strip_prefix('~') {
        Some("") => Ok(base),
        Some(offset) => Ok(base + number(offset)?),
        None if word.contains('.') => number(word),
        None => Ok(number(word)? + 0.5),
    }
}

/// Changes the width to `size`, over `time` ticks.
#[expect(clippy::float_cmp, reason = "vanilla compares the sizes exactly")]
fn resize(border: &mut Border, size: f64, time: i64) -> Result<String, String> {
    let now = border.size();
    if size == now {
        return Err("Nothing changed. The world border is already that size".to_owned());
    }
    if size < 1.0 {
        return Err("World border cannot be smaller than 1 block wide".to_owned());
    }
    if size > MAX_SIZE {
        return Err(format!(
            "World border cannot be bigger than {MAX_SIZE} blocks wide"
        ));
    }
    if time == 0 {
        border.set_size(size);
        return Ok(format!("Set the world border to {size:.1} block(s) wide"));
    }
    border.lerp_size(now, size, time);
    let verb = if size > now { "Growing" } else { "Shrinking" };
    let seconds = time / 20;
    Ok(format!(
        "{verb} the world border to {size:.1} block(s) wide over {seconds} second(s)"
    ))
}

fn center(border: &mut Border, x: f64, z: f64) -> Result<String, String> {
    if border.center() == Vec3::new(x, 0.0, z) {
        return Err("Nothing changed. The world border is already centered there".to_owned());
    }
    if x.abs() > MAX_CENTER || z.abs() > MAX_CENTER {
        return Err(format!(
            "World border cannot be further out than {MAX_CENTER} blocks"
        ));
    }
    border.set_center(x, z);
    Ok(format!(
        "Set the center of the world border to {x:.2}, {z:.2}"
    ))
}

/// Sets a harm setting, which cannot be negative.
#[expect(clippy::float_cmp, reason = "vanilla compares the values exactly")]
fn harm(field: &mut f64, word: &str, same: &str) -> Result<f64, String> {
    let value = number(word)?;
    if value < 0.0 {
        return Err(format!("Float must not be less than 0.0, found {value}"));
    }
    if *field == value {
        return Err(format!("Nothing changed. {same}"));
    }
    *field = value;
    Ok(value)
}

/// Sets a warning setting.
fn warning(field: &mut i32, value: i32, same: &str) -> Result<i32, String> {
    if *field == value {
        return Err(format!("Nothing changed. {same}"));
    }
    *field = value;
    Ok(value)
}

/// What a command that changes the border does to it, and what it says.
fn change(border: &mut Border, i: &Invocation, at: [f64; 3]) -> Result<String, String> {
    let time = match i.args.get("time") {
        Some(word) => ticks(word)?,
        None => 0,
    };
    match i.syntax {
        // `add` goes on from a change under way.
        0 | 1 => {
            let size = border.size() + number(i.arg("distance"))?;
            resize(border, size, border.lerp_time().saturating_add(time))
        }
        2 | 3 => resize(border, number(i.arg("distance"))?, time),
        4 => {
            let x = coordinate(i.arg("x"), at[0])?;
            center(border, x, coordinate(i.arg("z"), at[2])?)
        }
        5 => {
            let same = "The world border damage is already that amount";
            let v = harm(&mut border.damage_per_block, i.arg("damage"), same)?;
            Ok(format!(
                "Set the world border damage to {v:.2} per block each second"
            ))
        }
        6 => {
            let same = "The world border damage buffer is already that distance";
            let v = harm(&mut border.safe_zone, i.arg("distance"), same)?;
            Ok(format!(
                "Set the world border damage buffer to {v:.2} block(s)"
            ))
        }
        8 => {
            let same = "The world border warning is already that distance";
            let blocks = i.arg("blocks").parse().unwrap_or(0);
            let v = warning(&mut border.warning_blocks, blocks, same)?;
            Ok(format!(
                "Set the world border warning distance to {v} block(s)"
            ))
        }
        _ => {
            let same = "The world border warning is already that amount of time";
            let time = i32::try_from(time).unwrap_or(i32::MAX);
            let v = warning(&mut border.warning_time, time, same)?;
            Ok(format!(
                "Set the world border warning time to {} second(s)",
                v / 20
            ))
        }
    }
}

pub(super) fn worldborder(st: &mut State, by: &Source, i: &Invocation) {
    let world = by.world.clone();
    let mut border = st.border_of(&world);
    // `get`
    if i.syntax == 7 {
        let size = border.size();
        return st.answer(
            by,
            &format!("The world border is currently {size:.0} block(s) wide"),
        );
    }
    let at = by.position;
    match change(&mut border, i, at) {
        Ok(message) => {
            st.set_border(&world, border);
            st.success(by, &message);
        }
        Err(why) => st.reply(by, &why),
    }
}
