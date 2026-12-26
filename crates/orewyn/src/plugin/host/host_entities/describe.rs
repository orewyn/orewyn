//! The values that `describe` sets ([ADR-0261](../../../../docs/adr/ADR-0261-display-entity-data.md)).
//! Each key is checked against the type of the entity and turned into its index in the
//! synchronised data of vanilla 26.4.

use crate::kernel::Worlds;
use crate::model::item::ItemData;
use crate::model::{Metadata, MetadataValue};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;
use orewyn_shared::world::tag::{Tag, binary};

/// The most bytes of one call: a long text and an item with its components.
const MAX_DATA: usize = 16_384;
/// The most styled runs of one text. With [`MAX_DATA`] this bounds what an entity keeps.
const MAX_SPANS: usize = 512;
/// The shared flag that outlines an entity.
const GLOWING: i8 = 0x40;
/// The bits of a packed brightness: block light in 4 to 7, sky light in 20 to 23.
const LIGHT: i32 = 0x00F0_00F0;

/// What a value must be.
enum Form {
    /// A whole number in a range.
    Int(i32, i32),
    /// A byte in a range.
    Byte(i8, i8),
    /// A finite number.
    Float,
    /// A finite number that is not negative.
    Size,
    Bool,
    Vector,
    Quaternion,
    Text,
    Item,
    State,
    Brightness,
    Glowing,
}

/// Where a key of an entity type goes, and what it takes.
fn slot(kind: &str, key: &str) -> Option<(u8, Form)> {
    if key == "glowing" {
        return Some((0, Form::Glowing));
    }
    if kind == "interaction" {
        return Some(match key {
            "width" => (8, Form::Size),
            "height" => (9, Form::Size),
            "response" => (10, Form::Bool),
            _ => return None,
        });
    }
    let own = match (kind, key) {
        ("block_display", "block_state") => Some((23, Form::State)),
        ("item_display", "item") => Some((23, Form::Item)),
        ("item_display", "item_display") => Some((24, Form::Byte(0, 9))),
        ("text_display", "text") => Some((23, Form::Text)),
        ("text_display", "line_width") => Some((24, Form::Int(0, i32::MAX))),
        ("text_display", "background") => Some((25, Form::Int(i32::MIN, i32::MAX))),
        ("text_display", "text_opacity") => Some((26, Form::Byte(i8::MIN, i8::MAX))),
        ("text_display", "style_flags") => Some((27, Form::Byte(0, 31))),
        ("block_display" | "item_display" | "text_display", _) => None,
        _ => return None,
    };
    own.or_else(|| display(key))
}

/// The keys that every display entity has.
fn display(key: &str) -> Option<(u8, Form)> {
    Some(match key {
        "start_interpolation" => (8, Form::Int(i32::MIN, i32::MAX)),
        "interpolation_duration" => (9, Form::Int(0, i32::MAX)),
        "teleport_duration" => (10, Form::Int(0, 59)),
        "translation" => (11, Form::Vector),
        "scale" => (12, Form::Vector),
        "left_rotation" => (13, Form::Quaternion),
        "right_rotation" => (14, Form::Quaternion),
        "billboard" => (15, Form::Byte(0, 3)),
        "brightness" => (16, Form::Brightness),
        "view_range" => (17, Form::Size),
        "shadow_radius" => (18, Form::Size),
        "shadow_strength" => (19, Form::Float),
        "width" => (20, Form::Size),
        "height" => (21, Form::Size),
        "glow_color_override" => (22, Form::Int(-1, 0x00FF_FFFF)),
        _ => return None,
    })
}

fn floats<const N: usize>(tag: &Tag) -> Option<[f32; N]> {
    let Tag::List(items) = tag else { return None };
    let finite = |t: &Tag| match t {
        Tag::Float(v) if v.is_finite() => Some(*v),
        _ => None,
    };
    let numbers: Vec<f32> = items.iter().map(finite).collect::<Option<_>>()?;
    numbers.try_into().ok()
}

fn bytes(tag: &Tag) -> Option<Vec<u8>> {
    let Tag::ByteArray(v) = tag else { return None };
    Some(v.iter().map(|b| b.cast_unsigned()).collect())
}

fn item(items: &ItemData, sent: &[u8]) -> Option<MetadataValue> {
    let mut slots = host_items::read(items, sent, None).ok()?;
    let (_, stack) = slots.pop().filter(|_| slots.is_empty())?;
    stack.map(MetadataValue::Item)
}

fn value(worlds: &Worlds, form: &Form, tag: &Tag) -> Option<MetadataValue> {
    Some(match (form, tag) {
        (Form::Int(low, high), Tag::Int(v)) if (low..=high).contains(&v) => MetadataValue::Int(*v),
        (Form::Byte(low, high), Tag::Byte(v)) if (low..=high).contains(&v) => {
            MetadataValue::Byte(*v)
        }
        (Form::Float, Tag::Float(v)) if v.is_finite() => MetadataValue::Float(*v),
        (Form::Size, Tag::Float(v)) if v.is_finite() && *v >= 0.0 => MetadataValue::Float(*v),
        (Form::Bool, Tag::Byte(v)) => MetadataValue::Bool(*v != 0),
        (Form::Glowing, Tag::Byte(v)) => MetadataValue::Byte(if *v == 0 { 0 } else { GLOWING }),
        (Form::Vector, list) => MetadataValue::Vector(floats(list)?),
        (Form::Quaternion, list) => MetadataValue::Quaternion(floats(list)?),
        (Form::Text, sent) => {
            let items = worlds.item_data().unwrap_or_default();
            let text = host_items::text(&items.table, &bytes(sent)?).ok()?;
            MetadataValue::Text((text.spans.len() <= MAX_SPANS).then_some(text)?)
        }
        (Form::Item, sent) => {
            let items = worlds.item_data().ok()?;
            item(&items, &bytes(sent)?)?
        }
        (Form::State, Tag::Int(v)) => {
            worlds.state_name(u32::try_from(*v).ok()?).ok()?;
            MetadataValue::BlockState(*v)
        }
        (Form::Brightness, Tag::Int(v)) if *v == -1 || *v & !LIGHT == 0 => MetadataValue::Int(*v),
        _ => return None,
    })
}

/// The values of one `describe` of an entity of this type.
pub(crate) fn metadata(
    worlds: &Worlds,
    kind: &str,
    data: &[u8],
) -> Result<Vec<Metadata>, ContractError> {
    if data.len() > MAX_DATA {
        return Err(failed(format!("at most {MAX_DATA} bytes of entity data")));
    }
    let compound = binary::read(data).map_err(|_| failed("the entity data does not read"))?;
    compound
        .iter()
        .map(|(key, tag)| {
            let (index, form) =
                slot(kind, key).ok_or_else(|| failed(format!("a `{kind}` has no `{key}`")))?;
            let value = value(worlds, &form, tag)
                .ok_or_else(|| failed(format!("`{key}` of a `{kind}` cannot be that")))?;
            Ok((index, value))
        })
        .collect()
}
