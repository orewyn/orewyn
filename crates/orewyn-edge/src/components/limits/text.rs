//! What vanilla's text codec reads
//! ([ADR-0739](../../../../../docs/adr/ADR-0729-texts-in-item-data-are-checked-like-vanillas-text-codec.md)).
//! The packets take any compound, and a client disconnects on one that it cannot decode.

mod contents;
mod events;

use crate::protocol::Nbt;

use super::super::registries::Registries;
use super::super::values::{entries, unwrapped};
use super::Shape::{self, Check, Fields, Identifier, Number, Text};

/// A string, a compound or a list of components.
pub(super) const COMPONENT: Shape = Check(component);

const STYLE: Shape = Fields(&[
    ("color", false, Check(color)),
    ("shadow_color", false, Check(shadow_color)),
    ("bold", false, Number),
    ("italic", false, Number),
    ("underlined", false, Number),
    ("strikethrough", false, Number),
    ("obfuscated", false, Number),
    ("insertion", false, Text),
    ("font", false, Identifier),
    ("click_event", false, Check(events::click)),
    ("hover_event", false, Check(events::hover)),
    ("extra", false, Check(parts)),
]);

/// Whether the compound is of the kind that its field `key` names. Without that field, any
/// kind will do.
fn dispatch(nbt: &Nbt, key: &str, kinds: &[(&str, Shape)], regs: &Registries) -> bool {
    let named = nbt.as_compound().and_then(|c| c.get(key)).map(Nbt::as_str);
    kinds
        .iter()
        .filter(|(name, _)| named.is_none_or(|named| named == Some(*name)))
        .any(|(_, shape)| shape.passes(nbt, regs))
}

fn component(nbt: &Nbt, regs: &Registries) -> bool {
    match nbt {
        Nbt::String(_) => true,
        Nbt::List(_) => parts(nbt, regs),
        Nbt::Compound(_) => STYLE.passes(nbt, regs) && contents::fits(nbt, regs),
        _ => false,
    }
}

/// A list of at least one component. It borrows: components nest, and a copy at each level
/// would cost the size of the text times its depth.
fn parts(nbt: &Nbt, regs: &Registries) -> bool {
    let Nbt::List(list) = nbt else {
        return false;
    };
    !list.items().is_empty()
        && list
            .items()
            .iter()
            .all(|part| component(unwrapped(part), regs))
}

/// A chat colour by name, or `#` and at most six hexadecimal digits.
fn color(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_str()
        .is_some_and(|color| match color.strip_prefix('#') {
            Some(hex) => {
                i32::from_str_radix(hex, 16).is_ok_and(|rgb| (0..=0xFF_FFFF).contains(&rgb))
            }
            None => crate::model::TEAM_COLORS.contains(&color),
        })
}

/// One number, or red, green, blue and alpha.
fn shadow_color(nbt: &Nbt, regs: &Registries) -> bool {
    Number.passes(nbt, regs)
        || entries(nbt).is_some_and(|c| c.len() == 4 && c.iter().all(|n| Number.passes(n, regs)))
}
