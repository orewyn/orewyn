//! How a mob that a vanilla world holds looks and what it is called, under the keys that
//! vanilla 26.4.1 saves them.
//!
//! `ponytail:` what a mob wears or holds, its sound variant and who owns it are not shown,
//! and a changed size does not change its box. Upgrade path: the equipment packet, and
//! metadata values for the references.

use orewyn_shared::world::tag::{Compound, Tag};
use orewyn_shared::world::{BlockRegistry, SavedCart, SavedPlaced};

use super::{VanillaContainers, decode, stack::int};
use crate::convert::{cart_compound, cart_of, cart_with, stand_with};
use crate::model::appearance::{DYES, Out, Packed, name_of, row, villager};
use crate::model::{AppearanceFormat, Bucketed, Metadata, MetadataValue};
use crate::tag::bytes_or_none;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

pub(super) mod bucket;
mod enderman;
mod interactive;
mod mannequin;
pub(super) mod name;

impl AppearanceFormat for VanillaContainers {
    fn bucketed(&self, kind: &str, mob: &Bucketed<'_>) -> Vec<u8> {
        encode_to_vec(&bucket::fill(kind, mob))
    }

    fn unbucketed(&self, kind: &str, components: &[u8]) -> (Vec<u8>, i32) {
        let (nbt, age) = bucket::empty(kind, &decode(components));
        (bytes_or_none(&nbt), age)
    }

    fn appearance(&self, kind: &str, nbt: &[u8]) -> Vec<Metadata> {
        let c = decode(nbt);
        let mut out = Packed::default();
        named(&c, &mut out);
        if set(&c, "NoGravity") {
            out.value(5, MetadataValue::Bool(true));
        }
        looks(kind, &c, &mut out);
        own_flags(kind, &c, &mut out);
        if kind == "mannequin" {
            mannequin::show(&c, &mut out);
        }
        out.finish()
    }

    fn carried_block(&self, blocks: &BlockRegistry, nbt: &[u8]) -> Option<u32> {
        enderman::carried(blocks, &decode(nbt))
    }

    fn with_carried_block(&self, blocks: &BlockRegistry, nbt: &[u8], state: u32) -> Vec<u8> {
        encode_to_vec(&enderman::carry(blocks, decode(nbt), state))
    }

    fn stand_with(&self, stand: &SavedPlaced, data: &[u8]) -> Option<SavedPlaced> {
        stand_with(stand, &decode(data))
    }

    fn cart_with(&self, cart: &SavedCart, data: &[u8]) -> Option<SavedCart> {
        cart_with(cart, &decode(data))
    }

    fn cart_data(&self, saved: &SavedCart) -> Option<Vec<u8>> {
        let entity = cart_compound(saved, "a minecart").ok()?;
        Some(encode_to_vec(&entity))
    }

    fn cart_of_data(&self, data: &[u8]) -> Option<SavedCart> {
        cart_of(&decode(data))
    }
}

fn set(c: &NbtCompound, key: &str) -> bool {
    int(c.get(key)).is_some_and(|v| v != 0)
}

fn number(c: &NbtCompound, key: &str) -> Option<i32> {
    i32::try_from(int(c.get(key))?).ok()
}

fn named(c: &NbtCompound, out: &mut Packed) {
    if let Some(text) = c.get("CustomName").and_then(name::text) {
        out.value(2, MetadataValue::OptionalText(text));
        if set(c, "CustomNameVisible") {
            out.value(3, MetadataValue::Bool(true));
        }
    }
}

/// The keys that an NPC's look has too.
fn looks(kind: &str, c: &NbtCompound, out: &mut Packed) {
    let string = |v: &str| Tag::String(v.to_owned());
    let mut key = |key: &str, tag: Tag| {
        out.key(kind, key, &tag);
    };
    // The variant is a name, or a number of the kind's own list.
    let variant = c.get("variant").or_else(|| c.get("Type"));
    if let Some(name) = variant.or_else(|| c.get("type")).and_then(Nbt::as_str) {
        key("variant", string(name));
    }
    let numbered = number(c, "Variant").or_else(|| number(c, "RabbitType"));
    if let Some(name) = numbered.and_then(|n| name_of(kind, "variant", n)) {
        key("variant", string(name));
    }
    if let Some(stage) = c.get("weather_state").and_then(Nbt::as_str) {
        key("weather_state", string(stage));
    }
    for (stored, look) in [("Color", "color"), ("CollarColor", "collar_color")] {
        let dye = number(c, stored).and_then(|n| DYES.get(usize::try_from(n).ok()?));
        if let Some(dye) = dye {
            key(look, string(dye));
        }
    }
    for (stored, look) in [
        ("Sheared", "sheared"),
        ("sheared", "sheared"),
        ("Sitting", "sitting"),
        ("Sleeping", "sleeping"),
        ("Pumpkin", "pumpkin"),
        ("powered", "charged"),
        ("IsBaby", "baby"),
    ] {
        if c.get(stored).is_some() {
            key(look, Tag::Byte(set(c, stored).into()));
        }
    }
    if c.get("Owner").is_some() {
        key("tamed", Tag::Byte(1));
    }
    // A cube saves one less than its size.
    if let Some(size) = number(c, "Size") {
        key("size", Tag::Int(size.saturating_add(1)));
    }
    if let Some(size) = number(c, "size") {
        key("size", Tag::Int(size));
    }
    for (stored, look) in [("AttachFace", "attach_face"), ("Peek", "peek")] {
        if let Some(n) = number(c, stored) {
            let name = name_of(kind, look, n).map(string);
            key(look, name.unwrap_or(Tag::Int(n)));
        }
    }
    if let Some(state) = number(c, "PuffState") {
        key("puff_state", Tag::Int(state));
    }
    of_a_villager(kind, c, out);
}

fn of_a_villager(kind: &str, c: &NbtCompound, out: &mut Packed) {
    let Some(data) = c.get("VillagerData").and_then(Nbt::as_compound) else {
        return;
    };
    let mut look = Compound::new();
    for (stored, key) in [("type", "villager_type"), ("profession", "profession")] {
        if let Some(name) = data.get(stored).and_then(Nbt::as_str) {
            look.insert(key.to_owned(), Tag::String(name.to_owned()));
        }
    }
    if let Some(level) = number(data, "level") {
        look.insert("level".to_owned(), Tag::Int(level));
    }
    if let Ok(Some((index, value))) = villager(kind, &mut look) {
        out.value(index, value);
    }
}

/// The keys that only a mob of a world has.
// complexity: 21, from before the limit (#1446)
fn own_flags(kind: &str, c: &NbtCompound, out: &mut Packed) {
    match kind {
        // What the cart's screen shows.
        "command_block_minecart" => {
            let command = c.get("Command").and_then(Nbt::as_str);
            let command = command.unwrap_or_default().into();
            out.value(13, MetadataValue::String(command));
            let output = c.get("LastOutput").and_then(name::text);
            out.value(14, MetadataValue::Text(output.unwrap_or_default()));
        }
        "horse" | "donkey" | "mule" | "llama" | "trader_llama" | "skeleton_horse"
        | "zombie_horse" | "camel" | "camel_husk" => {
            if set(c, "Tame") {
                out.bits(18, Out::Byte, 0x02);
            }
            // The others have another value there, or none.
            let carries = matches!(kind, "donkey" | "mule" | "llama" | "trader_llama");
            if carries && set(c, "ChestedHorse") {
                out.value(19, MetadataValue::Bool(true));
            }
            // A horse's colour and markings are saved as the client takes them.
            let coat = number(c, "Variant").filter(|v| v & 0xff < 7 && (0..5).contains(&(v >> 8)));
            if let ("horse", Some(coat), Some(at)) = (kind, coat, row(kind, "color")) {
                out.value(at.index, MetadataValue::Int(coat));
            }
        }
        "fox" if set(c, "Crouching") => out.bits(19, Out::Byte, 0x04),
        "goat" => {
            for (index, key) in [
                (18, "IsScreamingGoat"),
                (19, "HasLeftHorn"),
                (20, "HasRightHorn"),
            ] {
                if c.get(key).is_some() {
                    out.value(index, MetadataValue::Bool(set(c, key)));
                }
            }
        }
        "panda" => {
            const GENES: [&str; 7] = [
                "normal",
                "lazy",
                "worried",
                "playful",
                "brown",
                "weak",
                "aggressive",
            ];
            for (index, key) in [(21, "MainGene"), (22, "HiddenGene")] {
                let gene = c.get(key).and_then(Nbt::as_str);
                let at = gene.and_then(|g| GENES.iter().position(|n| *n == g));
                if let Some(at) = at.and_then(|at| i8::try_from(at).ok()) {
                    out.value(index, MetadataValue::Byte(at));
                }
            }
        }
        "tropical_fish" => {
            if let Some(variant) = number(c, "Variant") {
                out.value(17, MetadataValue::Int(variant));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
