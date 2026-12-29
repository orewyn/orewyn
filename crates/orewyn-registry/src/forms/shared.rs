//! Forms that several registries use: numbers, sounds, text, colours and particles.

use serde_json::Value;

use crate::dialog::text as dialog;
use crate::form::{Check, Field, Form, id, opt, req};

pub(super) const ANY_INT: Form = Form::Int(i32::MIN as i64, i32::MAX as i64);
pub(super) const NUMBER: Form = Form::Num(f64::MIN, f64::MAX);
/// Above zero as a `float`.
pub(super) const POSITIVE: Form = Form::Num(f32::MIN_POSITIVE as f64, f64::MAX);
pub(super) const IDENTIFIER: Form = Form::Id;
pub(super) const BOOL: Form = Form::Bool;
const FLAG: Form = Form::Custom(flag);

/// A boolean, which the NBT of a dialog writes as 0 or 1.
fn flag(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if check.item.is_some() && matches!(value.as_i64(), Some(0 | 1)) {
        return Ok(());
    }
    check.value(&BOOL, value)
}
pub(super) const UNIT: Form = Form::Num(0.0, 1.0);

static SOUND_INLINE: [Field; 2] = [req("sound_id", &IDENTIFIER), opt("range", &NUMBER)];
/// A sound that the client has, or one of a resource pack.
pub(super) const SOUND: Form =
    Form::Either(&[&Form::Entry("sound_event"), &Form::Object(&SOUND_INLINE)]);

/// The colour names of a text.
const COLOURS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// Whether `text` is `#` and `digits` hex digits.
fn hex(text: &str, digits: usize) -> bool {
    text.strip_prefix('#')
        .is_some_and(|h| h.len() == digits && h.chars().all(|c| c.is_ascii_hexdigit()))
}

fn text_colour(value: &Value, _: &mut Check<'_>) -> Result<(), String> {
    let colour = value.as_str().filter(|c| COLOURS.contains(c) || hex(c, 6));
    colour
        .map(drop)
        .ok_or_else(|| format!("`{value}` is no colour"))
}

static TEXT_FIELDS: [Field; 18] = [
    opt("type", &Form::Word(&["text", "translatable", "keybind"])),
    opt("text", &Form::Str),
    opt("translate", &Form::Str),
    opt("fallback", &Form::Str),
    opt("keybind", &Form::Str),
    opt("with", &Form::List(&Form::Either(&[&NUMBER, &BOOL, &TEXT]))),
    opt("extra", &Form::Custom(extra)),
    opt("color", &Form::Custom(text_colour)),
    opt("bold", &FLAG),
    opt("italic", &FLAG),
    opt("underlined", &FLAG),
    opt("strikethrough", &FLAG),
    opt("obfuscated", &FLAG),
    opt("click_event", &Form::Custom(dialog::click)),
    opt("hover_event", &Form::Custom(dialog::hover)),
    opt("insertion", &Form::Custom(dialog::insertion)),
    opt("font", &Form::Custom(dialog::font)),
    opt("shadow_color", &Form::Custom(dialog::shadow)),
];

fn extra(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let parts = value.as_array().filter(|p| !p.is_empty());
    let parts = parts.ok_or("expected a list with a text in it")?;
    parts.iter().try_for_each(|part| text(part, check))
}

/// A text component. Only that of a dialog has events.
fn text(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    match value {
        Value::String(_) => Ok(()),
        Value::Array(_) => extra(value, check),
        _ => {
            check.object(&TEXT_FIELDS, value, None)?;
            // A `type` says which key the client reads.
            let typed = match value.get("type").and_then(Value::as_str) {
                Some("translatable") => Some("translate"),
                other => other,
            };
            if typed.is_some_and(|key| value.get(key).is_none()) {
                return Err("a text does not have what its `type` says".into());
            }
            let content = ["text", "translate", "keybind"];
            let has = content.iter().any(|k| value.get(k).is_some());
            has.then_some(())
                .ok_or_else(|| "a text has no `text`, `translate` or `keybind`".into())
        }
    }
}

pub(crate) const TEXT: Form = Form::Custom(text);

/// The particles that have options of their own, which are checked only for those below.
const WITH_OPTIONS: [&str; 24] = [
    "block",
    "block_marker",
    "falling_dust",
    "dust_pillar",
    "block_crumble",
    "dust",
    "dust_color_transition",
    "entity_effect",
    "effect",
    "instant_effect",
    "flash",
    "tinted_leaves",
    "item",
    "vibration",
    "sculk_charge",
    "shriek",
    "trail",
    "dragon_breath",
    "geyser",
    "geyser_base",
    "geyser_poof",
    "geyser_plume",
    "current_down",
    "bubble_column_up",
];

/// The colour of a particle, which is a number or three parts and never text.
fn dust_colour(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    match value.as_array() {
        Some(parts) if parts.len() == 3 => parts.iter().try_for_each(|p| check.value(&UNIT, p)),
        Some(_) => Err("expected three numbers".into()),
        None => check.value(&ANY_INT, value),
    }
}

static DUST: [Field; 2] = [
    req("color", &Form::Custom(dust_colour)),
    req("scale", &Form::Num(0.01, 4.0)),
];

fn particle(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let name = value.get("type").ok_or("a particle has no `type`")?;
    check.entry("particle_type", name)?;
    let name = id(name)?;
    match name.strip_prefix("minecraft:").unwrap_or(&name) {
        "dust" => check.object(&DUST, value, Some("type")),
        short if WITH_OPTIONS.contains(&short) => Err(format!(
            "Orewyn does not check the options of the particle `{name}`"
        )),
        _ => check.object(&[], value, Some("type")),
    }
}

pub(super) const PARTICLE: Form = Form::Custom(particle);

/// A colour as vanilla writes it, `#rrggbb` or a number.
fn rgb(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    colour(value, check, 6)
}

pub(super) fn argb(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    colour(value, check, 8)
}

fn colour(value: &Value, check: &mut Check<'_>, digits: usize) -> Result<(), String> {
    match value.as_str() {
        Some(text) if hex(text, digits) => Ok(()),
        Some(_) => Err(format!("`{value}` is no colour of {digits} digits")),
        None => check.value(&ANY_INT, value),
    }
}

pub(super) const RGB: Form = Form::Custom(rgb);
