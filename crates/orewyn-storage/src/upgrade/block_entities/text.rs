//! Where block entities, item stacks and entities hold text components, and the
//! conversions of the components themselves.

use orewyn_protocol::{Nbt, NbtCompound};
use serde_json::Value;

use crate::upgrade::fixer::FixError;
use crate::upgrade::nbt::{child, each};

use super::util::{bool_tag, compound, list, map_list, text_tag};

/// The JSON of the component that shows nothing.
pub(crate) const EMPTY: &str = "{\"text\":\"\"}";

/// The JSON of a translated component.
pub(crate) fn translatable_json(key: &str) -> String {
    serde_json::json!({ "translate": key }).to_string()
}

/// The `translate` key of a component held as JSON text.
pub(crate) fn translate_key(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    Some(value.get("translate")?.as_str()?.to_owned())
}

/// Calls `f` for each text component that a block entity holds.
pub(crate) fn block_entity(
    c: &mut NbtCompound,
    f: &mut dyn FnMut(&mut Nbt),
) -> Result<(), FixError> {
    for key in ["CustomName", "LastOutput"] {
        if let Some(tag) = c.get_mut(key) {
            f(tag);
        }
    }
    for side in ["front_text", "back_text"] {
        child(c, side, |text| {
            map_list(text, "messages", &mut *f);
            map_list(text, "filtered_messages", &mut *f);
            Ok(())
        })?;
    }
    child(c, "components", |m| components(m, f))
}

/// Calls `f` for each text component in the data components of an item stack.
pub(crate) fn item(c: &mut NbtCompound, f: &mut dyn FnMut(&mut Nbt)) -> Result<(), FixError> {
    child(c, "components", |m| components(m, f))
}

fn components(c: &mut NbtCompound, f: &mut dyn FnMut(&mut Nbt)) -> Result<(), FixError> {
    for key in ["minecraft:custom_name", "minecraft:item_name"] {
        if let Some(tag) = c.get_mut(key) {
            f(tag);
        }
    }
    map_list(c, "minecraft:lore", &mut *f);
    child(c, "minecraft:written_book_content", |book| {
        each(book, "pages", |page| {
            for key in ["raw", "filtered"] {
                if let Some(tag) = page.get_mut(key) {
                    f(tag);
                }
            }
            Ok(())
        })
    })
}

/// Parses the JSON string of a component into NBT. Text that is not JSON stays.
pub(crate) fn unflatten(tag: &mut Nbt) {
    let Nbt::String(json) = tag else { return };
    if let Ok(value) = serde_json::from_str::<Value>(json)
        && let Some(nbt) = from_json(&value)
    {
        *tag = nbt;
    }
}

/// JSON as vanilla converts it: the smallest number type that holds the value.
fn from_json(value: &Value) -> Option<Nbt> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => bool_tag(*b),
        Value::Number(n) => number(n)?,
        Value::String(s) => text_tag(s.clone()),
        Value::Array(items) => list(items.iter().filter_map(from_json).collect()),
        // Sorted, so the result does not depend on the `preserve_order` feature of serde_json.
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by_key(|(k, _)| k.as_str());
            compound(
                entries
                    .into_iter()
                    .filter_map(|(k, v)| Some((k.as_str(), from_json(v)?))),
            )
        }
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "a number gets the narrowest tag that holds it exactly"
)]
fn number(n: &serde_json::Number) -> Option<Nbt> {
    let integer = n.as_i64().or_else(|| {
        let d = n.as_f64()?;
        (d.fract() == 0.0 && d.abs() < i64::MAX as f64).then_some(d as i64)
    });
    if let Some(v) = integer {
        return Some(if let Ok(b) = i8::try_from(v) {
            Nbt::Byte(b)
        } else if let Ok(s) = i16::try_from(v) {
            Nbt::Short(s)
        } else {
            i32::try_from(v).map_or(Nbt::Long(v), Nbt::Int)
        });
    }
    let d = n.as_f64()?;
    Some(if f64::from(d as f32) == d {
        Nbt::Float(d as f32)
    } else {
        Nbt::Double(d)
    })
}

/// Calls `f` for the component `tag` and each component in it, the inner ones first.
pub(crate) fn each_component(tag: &mut Nbt, f: fn(&mut NbtCompound)) {
    match tag {
        Nbt::List(_) => {
            let mut holder = NbtCompound::new().with("l", tag.clone());
            map_list(&mut holder, "l", |item| each_component(item, f));
            if let Some(changed) = holder.remove("l") {
                *tag = changed;
            }
        }
        Nbt::Compound(c) => {
            map_list(c, "extra", |item| each_component(item, f));
            if let Some(separator) = c.get_mut("separator") {
                each_component(separator, f);
            }
            for hover in ["hoverEvent", "hover_event"] {
                hover_text(c, hover, f);
            }
            f(c);
        }
        _ => {}
    }
}

fn hover_text(c: &mut NbtCompound, key: &str, f: fn(&mut NbtCompound)) {
    let Some(Nbt::Compound(hover)) = c.get_mut(key) else {
        return;
    };
    if super::util::str_at(hover, "action") != Some("show_text") {
        return;
    }
    for field in ["contents", "value"] {
        if let Some(inner) = hover.get_mut(field) {
            each_component(inner, f);
        }
    }
}
