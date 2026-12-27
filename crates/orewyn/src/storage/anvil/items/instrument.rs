//! The instrument component of an item.

use crate::model::item::{Instrument, InstrumentRef};
use crate::wire::Nbt;

use super::decode;

const INSTRUMENT: &str = "minecraft:instrument";

/// A sound event: its name alone, or a compound that names it.
fn sound(value: &Nbt) -> Option<&str> {
    value
        .as_str()
        .or_else(|| value.as_compound()?.get("sound_id")?.as_str())
}

fn inline(value: &Nbt) -> Option<InstrumentRef> {
    let all = value.as_compound()?;
    let float = |key| match all.get(key) {
        Some(Nbt::Float(v)) if v.is_finite() && *v > 0.0 => Some(*v),
        _ => None,
    };
    let seconds = float("use_duration")?;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive, and a client's huge value saturates"
    )]
    let ticks = (seconds * 20.0) as u32;
    Some(InstrumentRef::Inline(Instrument {
        sound: sound(all.get("sound_event")?)?.to_owned(),
        ticks,
        range: float("range")?,
    }))
}

pub(super) fn instrument(components: &[u8]) -> Option<InstrumentRef> {
    let all = decode(components);
    let value = all.get(INSTRUMENT)?;
    match value.as_str() {
        Some(name) => Some(InstrumentRef::Named(name.to_owned())),
        None => inline(value),
    }
}
