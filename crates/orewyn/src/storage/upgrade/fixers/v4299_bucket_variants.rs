//! 1.21.5: the variants of mob buckets and paintings get their own components.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{dye_name, int_at, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4299, "bucket and painting variants")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    let Some(id) = str_at(c, "id").map(ToOwned::to_owned) else {
        return Ok(());
    };
    child(c, "components", |m| {
        match id.as_str() {
            "minecraft:salmon_bucket" => salmon(m),
            "minecraft:axolotl_bucket" => axolotl(m),
            "minecraft:tropical_fish_bucket" => tropical_fish(m),
            "minecraft:painting" => painting(m),
            _ => {}
        }
        Ok(())
    })
}

/// Takes `key` out of the bucket's entity data.
fn take(m: &mut NbtCompound, key: &str) -> Option<Nbt> {
    let Some(Nbt::Compound(data)) = m.get_mut("minecraft:bucket_entity_data") else {
        return None;
    };
    data.remove(key)
}

fn salmon(m: &mut NbtCompound) {
    if let Some(size) = take(m, "type") {
        m.insert("minecraft:salmon/size", size);
    }
}

fn axolotl(m: &mut NbtCompound) {
    let Some(Nbt::Int(variant)) = take(m, "Variant") else {
        return;
    };
    let name = match variant {
        1 => "wild",
        2 => "gold",
        3 => "cyan",
        4 => "blue",
        _ => "lucy",
    };
    m.insert("minecraft:axolotl/variant", text_tag(name));
}

fn tropical_fish(m: &mut NbtCompound) {
    let Some(tag) = take(m, "BucketVariantTag") else {
        return;
    };
    let holder = NbtCompound::new().with("v", tag);
    let Some(packed) = int_at(&holder, "v") else {
        return;
    };
    let pattern = match packed & 0xffff {
        0x100 => "sunstreak",
        0x200 => "snooper",
        0x300 => "dasher",
        0x400 => "brinely",
        0x500 => "spotty",
        1 => "flopper",
        0x101 => "stripey",
        0x201 => "glitter",
        0x301 => "blockfish",
        0x401 => "betty",
        0x501 => "clayfish",
        _ => "kob",
    };
    let color = |shift: u32| text_tag(dye_name((packed >> shift) & 0xff));
    m.insert("minecraft:tropical_fish/pattern", text_tag(pattern));
    m.insert("minecraft:tropical_fish/base_color", color(16));
    m.insert("minecraft:tropical_fish/pattern_color", color(24));
}

fn painting(m: &mut NbtCompound) {
    let Some(Nbt::Compound(mut data)) = m.get("minecraft:entity_data").cloned() else {
        return;
    };
    if str_at(&data, "id") != Some("minecraft:painting") {
        return;
    }
    let Some(variant) = data.remove("variant") else {
        return;
    };
    data.remove("id");
    if data.iter().next().is_none() {
        m.remove("minecraft:entity_data");
    } else {
        m.insert("minecraft:entity_data", Nbt::Compound(data));
    }
    m.insert("minecraft:painting/variant", variant);
}
