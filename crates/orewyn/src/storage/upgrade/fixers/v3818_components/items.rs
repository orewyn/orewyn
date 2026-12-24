//! The entries that only some items have.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    bool_tag, compound, ensure_namespaced, flag_at, int_at, list, list_at, str_at, text_tag,
};

use super::{Stack, books, explosion, pick};
use crate::storage::upgrade::fixers::v3820_profile::profile;

/// The entity data that a mob bucket holds.
const BUCKET_KEYS: &[&str] = &[
    "NoAI",
    "Silent",
    "NoGravity",
    "Glowing",
    "Invulnerable",
    "Health",
    "Age",
    "Variant",
    "HuntingCooldown",
    "BucketVariantTag",
];

pub(super) fn fix(stack: &mut Stack) {
    let id = stack.id.clone();
    match id.as_str() {
        "minecraft:crossbow" => {
            stack.take("Charged");
            non_empty(stack, "ChargedProjectiles", "minecraft:charged_projectiles");
        }
        "minecraft:bundle" => non_empty(stack, "Items", "minecraft:bundle_contents"),
        "minecraft:filled_map" => map(stack),
        "minecraft:potion"
        | "minecraft:splash_potion"
        | "minecraft:lingering_potion"
        | "minecraft:tipped_arrow" => potion(stack),
        "minecraft:writable_book" => books::writable(stack),
        "minecraft:written_book" => books::written(stack),
        "minecraft:suspicious_stew" => {
            stack.move_to("effects", "minecraft:suspicious_stew_effects");
        }
        "minecraft:debug_stick" => stack.move_to("DebugProperty", "minecraft:debug_stick_state"),
        "minecraft:pufferfish_bucket"
        | "minecraft:salmon_bucket"
        | "minecraft:cod_bucket"
        | "minecraft:tropical_fish_bucket"
        | "minecraft:axolotl_bucket"
        | "minecraft:tadpole_bucket" => bucket(stack),
        "minecraft:goat_horn" => stack.move_to("instrument", "minecraft:instrument"),
        "minecraft:knowledge_book" => stack.move_to("Recipes", "minecraft:recipes"),
        "minecraft:compass" => lodestone(stack),
        "minecraft:firework_rocket" => stack.sub_tag("Fireworks", fireworks),
        "minecraft:firework_star" => stack.sub_tag("Explosion", star),
        "minecraft:player_head" => {
            if let Some(owner) = stack.take("SkullOwner") {
                stack.set("minecraft:profile", profile(&owner));
            }
        }
        _ => {}
    }
}

/// Moves a list to a component; an empty list is dropped.
fn non_empty(stack: &mut Stack, key: &str, component: &str) {
    if let Some(value) = stack.take(key)
        && !matches!(&value, Nbt::List(l) if l.items().is_empty())
    {
        stack.set(component, value);
    }
}

fn map(stack: &mut Stack) {
    stack.move_to("map", "minecraft:map_id");
    let Some(tag) = stack.take("Decorations") else {
        return;
    };
    let tag = NbtCompound::new().with("d", tag);
    let mut out = NbtCompound::new();
    for entry in list_at(&tag, "d").unwrap_or_default() {
        if let Some(entry) = entry.as_compound() {
            let id = str_at(entry, "id").unwrap_or("").to_owned();
            out.insert(id, decoration(entry));
        }
    }
    if out.iter().next().is_some() {
        stack.set("minecraft:map_decorations", Nbt::Compound(out));
    }
}

fn decoration(old: &NbtCompound) -> Nbt {
    const TYPES: &str = "player frame red_marker blue_marker target_x target_point \
        player_off_map player_off_limits mansion monument banner_white banner_orange \
        banner_magenta banner_light_blue banner_yellow banner_lime banner_pink banner_gray \
        banner_light_gray banner_cyan banner_purple banner_blue banner_brown banner_green \
        banner_red banner_black red_x village_desert village_plains village_savanna \
        village_snowy village_taiga jungle_temple swamp_hut";
    let kind = int_at(old, "type").and_then(|t| usize::try_from(t).ok());
    let kind = kind.and_then(|t| TYPES.split_whitespace().nth(t));
    let double = |key| match old.get(key) {
        Some(Nbt::Double(v)) => *v,
        _ => 0.0,
    };
    #[expect(clippy::cast_possible_truncation, reason = "vanilla writes a float")]
    let rotation = double("rot") as f32;
    compound([
        (
            "type",
            text_tag(ensure_namespaced(kind.unwrap_or("player"))),
        ),
        ("x", Nbt::Double(double("x"))),
        ("z", Nbt::Double(double("z"))),
        ("rotation", Nbt::Float(rotation)),
    ])
}

fn potion(stack: &mut Stack) {
    let mut out = NbtCompound::new();
    if let Some(Nbt::String(potion)) = stack.take("Potion")
        && potion != "minecraft:empty"
    {
        out.insert("potion", Nbt::String(potion));
    }
    for (to, value) in pick(
        &mut stack.tag,
        &[
            ("CustomPotionColor", "custom_color"),
            ("custom_potion_effects", "custom_effects"),
        ],
    ) {
        out.insert(to, value);
    }
    if out.iter().next().is_some() {
        stack.set("minecraft:potion_contents", Nbt::Compound(out));
    }
}

fn bucket(stack: &mut Stack) {
    let keys: Vec<_> = BUCKET_KEYS.iter().map(|k| (*k, *k)).collect();
    let data = pick(&mut stack.tag, &keys);
    if !data.is_empty() {
        stack.set("minecraft:bucket_entity_data", compound(data));
    }
}

fn lodestone(stack: &mut Stack) {
    let pos = stack.take("LodestonePos");
    let dimension = stack.take("LodestoneDimension");
    if pos.is_none() && dimension.is_none() {
        return;
    }
    let tracked = flag_at(&stack.tag, "LodestoneTracked").unwrap_or(true);
    stack.take("LodestoneTracked");
    let mut out = NbtCompound::new();
    if let (Some(pos), Some(dimension)) = (pos, dimension) {
        let target = compound([("pos", pos), ("dimension", dimension)]);
        out.insert("target", target);
    }
    if !tracked {
        out.insert("tracked", bool_tag(false));
    }
    stack.set("minecraft:lodestone_tracker", Nbt::Compound(out));
}

fn fireworks(stack: &mut Stack, tag: &mut NbtCompound) {
    let explosions = list_at(tag, "Explosions").unwrap_or_default().iter();
    let explosions = explosions.filter_map(Nbt::as_compound);
    let explosions = explosions.map(|e| Nbt::Compound(explosion(e.clone())));
    let mut out = NbtCompound::new().with("explosions", list(explosions.collect()));
    #[expect(clippy::cast_possible_truncation, reason = "vanilla casts to a byte")]
    let flight = int_at(tag, "Flight").unwrap_or(0) as i8;
    out.insert("flight_duration", Nbt::Byte(flight));
    stack.set("minecraft:fireworks", Nbt::Compound(out));
    tag.remove("Explosions");
    tag.remove("Flight");
}

fn star(stack: &mut Stack, tag: &mut NbtCompound) {
    let explosion = Nbt::Compound(explosion(tag.clone()));
    stack.set("minecraft:firework_explosion", explosion);
    for key in ["Type", "Colors", "FadeColors", "Trail", "Flicker"] {
        tag.remove(key);
    }
}
