//! Display and interaction entities, under the keys that vanilla 26.4.1 saves them.
//!
//! `ponytail:` a `transformation` that is a matrix of 16 numbers, and a rotation given as
//! an axis and an angle, are not read: vanilla writes neither. Upgrade path: the matrix
//! decomposition of `com.mojang.math.Transformation`.

use orewyn_shared::world::BlockRegistry;
use uuid::Uuid;

use super::super::stack::{int, read_stack};
use super::super::{VanillaContainers, decode};
use super::name;
use crate::model::item::ItemTable;
use crate::model::{DisplayFormat, Metadata, MetadataValue};
use crate::storage::anvil::convert::block_state;
use crate::wire::{Encode as _, Nbt, NbtCompound};

const BILLBOARDS: [&str; 4] = ["fixed", "vertical", "horizontal", "center"];
const CONTEXTS: [&str; 10] = [
    "none",
    "thirdperson_lefthand",
    "thirdperson_righthand",
    "firstperson_lefthand",
    "firstperson_righthand",
    "head",
    "gui",
    "ground",
    "fixed",
    "on_shelf",
];
/// The bit of the shared flags that outlines an entity.
const GLOWING: i8 = 0x40;

impl DisplayFormat for VanillaContainers {
    fn display(
        &self,
        items: &ItemTable,
        blocks: Option<&BlockRegistry>,
        kind: &str,
        nbt: &[u8],
    ) -> Vec<Metadata> {
        if !crate::model::is_display_or_interaction(kind) {
            return Vec::new();
        }
        let c = decode(nbt);
        let mut out = Out(Vec::new());
        if int(c.get("Glowing")).is_some_and(|v| v != 0) {
            out.0.push((0, MetadataValue::Byte(GLOWING)));
        }
        if kind == "interaction" {
            out.float(8, c.get("width"));
            out.float(9, c.get("height"));
            out.flag(10, c.get("response"));
            return out.0;
        }
        shared(&c, &mut out);
        match kind {
            "block_display" => {
                let state = c.get("block_state").zip(blocks);
                let state = state.and_then(|(s, b)| block_state(b, s, "a block display").ok());
                if let Some(state) = state.and_then(|s| i32::try_from(s).ok()) {
                    out.0.push((23, MetadataValue::BlockState(state)));
                }
            }
            "item_display" => {
                let stack = c.get("item").and_then(Nbt::as_compound);
                if let Some(stack) = stack.and_then(|s| read_stack(items, s)) {
                    out.0.push((23, MetadataValue::Item(stack)));
                }
                out.choice(24, c.get("item_display"), &CONTEXTS);
            }
            _ => text_of(&c, &mut out),
        }
        out.0
    }

    fn clicked(&self, nbt: &[u8], attack: bool, player: Uuid, time: u64) -> Vec<u8> {
        let mut c = decode(nbt);
        let ints = player.as_bytes().as_chunks::<4>().0;
        let ints = ints.iter().map(|p| i32::from_be_bytes(*p)).collect();
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        let click = NbtCompound::new()
            .with("player", Nbt::IntArray(ints))
            .with("timestamp", Nbt::Long(time));
        let key = if attack { "attack" } else { "interaction" };
        c.insert(key, Nbt::Compound(click));
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }
}

/// The values found so far. A key that is missing or has another form adds nothing, so
/// the client keeps vanilla's default.
struct Out(Vec<Metadata>);

impl Out {
    fn int(&mut self, index: u8, tag: Option<&Nbt>) {
        if let Some(v) = int(tag).and_then(|v| i32::try_from(v).ok()) {
            self.0.push((index, MetadataValue::Int(v)));
        }
    }

    fn float(&mut self, index: u8, tag: Option<&Nbt>) {
        if let Some(v) = tag.and_then(number) {
            self.0.push((index, MetadataValue::Float(v)));
        }
    }

    fn flag(&mut self, index: u8, tag: Option<&Nbt>) {
        if let Some(v) = int(tag) {
            self.0.push((index, MetadataValue::Bool(v != 0)));
        }
    }

    /// The number of a name in `names`, as a byte.
    fn choice(&mut self, index: u8, tag: Option<&Nbt>, names: &[&str]) {
        let name = tag.and_then(Nbt::as_str);
        let at = name.and_then(|v| names.iter().position(|n| *n == v));
        if let Some(at) = at.and_then(|at| i8::try_from(at).ok()) {
            self.0.push((index, MetadataValue::Byte(at)));
        }
    }
}

/// A finite number of any numeric tag.
fn number(tag: &Nbt) -> Option<f32> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla reads a double as a float"
    )]
    let v = match tag {
        Nbt::Float(v) => *v,
        Nbt::Double(v) => *v as f32,
        other => f32::from(i16::try_from(int(Some(other))?).ok()?),
    };
    v.is_finite().then_some(v)
}

fn numbers<const N: usize>(tag: Option<&Nbt>) -> Option<[f32; N]> {
    let Some(Nbt::List(list)) = tag else {
        return None;
    };
    let all: Option<Vec<f32>> = list.items().iter().map(number).collect();
    all?.try_into().ok()
}

/// The fields of every display.
fn shared(c: &NbtCompound, out: &mut Out) {
    out.int(8, c.get("start_interpolation"));
    out.int(9, c.get("interpolation_duration"));
    out.int(10, c.get("teleport_duration"));
    if let Some(t) = c.get("transformation").and_then(Nbt::as_compound) {
        for (index, key) in [(11, "translation"), (12, "scale")] {
            if let Some(v) = numbers(t.get(key)) {
                out.0.push((index, MetadataValue::Vector(v)));
            }
        }
        for (index, key) in [(13, "left_rotation"), (14, "right_rotation")] {
            if let Some(v) = numbers(t.get(key)) {
                out.0.push((index, MetadataValue::Quaternion(v)));
            }
        }
    }
    out.choice(15, c.get("billboard"), &BILLBOARDS);
    if let Some(light) = c.get("brightness").and_then(Nbt::as_compound) {
        let level = |key| int(light.get(key)).and_then(|v| i32::try_from(v).ok());
        if let (Some(block @ 0..=15), Some(sky @ 0..=15)) = (level("block"), level("sky")) {
            out.0.push((16, MetadataValue::Int(block << 4 | sky << 20)));
        }
    }
    for (index, key) in [
        (17, "view_range"),
        (18, "shadow_radius"),
        (19, "shadow_strength"),
        (20, "width"),
        (21, "height"),
    ] {
        out.float(index, c.get(key));
    }
    out.int(22, c.get("glow_color_override"));
}

/// The fields of a text display.
fn text_of(c: &NbtCompound, out: &mut Out) {
    if let Some(text) = c.get("text").and_then(name::text) {
        out.0.push((23, MetadataValue::Text(text)));
    }
    out.int(24, c.get("line_width"));
    out.int(25, c.get("background"));
    if let Some(Nbt::Byte(opacity)) = c.get("text_opacity") {
        out.0.push((26, MetadataValue::Byte(*opacity)));
    }
    let set = |key| int(c.get(key)).is_some_and(|v| v != 0);
    let mut flags = 0;
    for (bit, key) in [(1, "shadow"), (2, "see_through"), (4, "default_background")] {
        flags |= if set(key) { bit } else { 0 };
    }
    flags |= match c.get("alignment").and_then(Nbt::as_str) {
        Some("left") => 8,
        Some("right") => 16,
        _ => 0,
    };
    if flags != 0 {
        out.0.push((27, MetadataValue::Byte(flags)));
    }
}

#[cfg(test)]
mod tests;
