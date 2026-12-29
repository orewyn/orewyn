//! The criterion, number formats and display names in the form of vanilla's file.

use crate::model::Text;
use crate::model::scoreboard::{DUMMY, NumberFormat, ScoreLooks};
use crate::wire::{Nbt, NbtCompound};

use super::{byte, component, text, to_nbt};

const CRITERION: &str = "CriteriaName";
const AUTO_UPDATE: &str = "display_auto_update";
const FORMAT: &str = "format";
const DISPLAY: &str = "display";

/// What an objective counts; vanilla leaves `dummy` out.
pub(super) fn criterion(saved: &NbtCompound) -> &str {
    text(saved, CRITERION).unwrap_or(DUMMY)
}

pub(super) fn auto_update(saved: &NbtCompound) -> bool {
    matches!(saved.get(AUTO_UPDATE), Some(Nbt::Byte(v)) if *v != 0)
}

/// The saved format, or `None` where Orewyn cannot read one.
pub(super) fn number_format(saved: &NbtCompound) -> Option<NumberFormat> {
    let format = saved.get(FORMAT).and_then(Nbt::as_compound)?;
    let kind = text(format, "type")?;
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "blank" => Some(NumberFormat::Blank),
        "fixed" => component(format, "value").map(NumberFormat::Fixed),
        "styled" => {
            let mut style = format.clone().with("text", Nbt::String(String::new()));
            style.remove("type");
            let style = Text::from_component(&Nbt::Compound(style), &|_| true);
            style.ok().map(NumberFormat::styled)
        }
        _ => None,
    }
}

pub(super) fn score_looks(saved: &NbtCompound) -> ScoreLooks {
    ScoreLooks {
        name: component(saved, DISPLAY),
        number_format: number_format(saved),
    }
}

fn format_nbt(format: &NumberFormat) -> Nbt {
    let kind = |name: &str| Nbt::String(format!("minecraft:{name}"));
    Nbt::Compound(match format {
        NumberFormat::Blank => NbtCompound::new().with("type", kind("blank")),
        NumberFormat::Styled(text) => NumberFormat::style(text).with("type", kind("styled")),
        NumberFormat::Fixed(text) => NbtCompound::new()
            .with("type", kind("fixed"))
            .with("value", to_nbt(text)),
    })
}

/// Writes `value` under `key`, or takes the key away.
fn put(saved: &mut NbtCompound, key: &str, value: Option<Nbt>) {
    match value {
        Some(value) => {
            saved.insert(key, value);
        }
        None => {
            saved.remove(key);
        }
    }
}

/// Writes a format over the saved one. One that says the same, or that Orewyn cannot read
/// and no plugin replaced, stays as it is.
pub(super) fn put_number_format(saved: &mut NbtCompound, now: Option<&NumberFormat>) {
    if number_format(saved).as_ref() != now {
        put(saved, FORMAT, now.map(format_nbt));
    }
}

pub(super) fn put_criterion(saved: &mut NbtCompound, now: &str) {
    if criterion(saved) != now {
        let written = (now != DUMMY).then(|| Nbt::String(now.to_owned()));
        put(saved, CRITERION, written);
    }
}

pub(super) fn put_auto_update(saved: &mut NbtCompound, now: bool) {
    if auto_update(saved) != now {
        put(saved, AUTO_UPDATE, now.then(|| byte(true)));
    }
}

/// Writes the looks of a score over what the file held of it.
pub(super) fn put_score_looks(saved: &mut NbtCompound, now: &ScoreLooks) {
    if component(saved, DISPLAY) != now.name {
        put(saved, DISPLAY, now.name.as_ref().map(to_nbt));
    }
    put_number_format(saved, now.number_format.as_ref());
}
