use serde_json::json;

use super::item;
use crate::storage::upgrade::fixers::{
    v4054_ominous_banner, v4055_attribute_ids, v4059_consumable, v4064_damage_resistant,
    v4175_components, v4299_bucket_variants, v4307_tooltip_display, v4649_trident_animation,
    v4888_name_tag, v4996_pot_decorations, v5007_swing_animation, v5008_explorer_maps,
    v5014_block_transformer, v5016_treasure_map, v5125_default_sounds,
};

#[test]
fn attributes_food_and_sounds() {
    for (step, from, to) in [
        (&v4055_attribute_ids::FIXER, "generic.armor", "armor"),
        (
            &v4888_name_tag::FIXER,
            "nameplate_distance",
            "name_tag_distance",
        ),
    ] {
        let stack = |id: &str| {
            json!({"id": "minecraft:stick", "components":
                {"minecraft:attribute_modifiers": {"modifiers": [{"type": id}]}}})
        };
        item(
            step,
            stack(&format!("minecraft:{from}")),
            stack(&format!("minecraft:{to}")),
        );
    }
    item(
        &v4059_consumable::FIXER,
        json!({"id": "minecraft:apple", "components": {"minecraft:food": {"nutrition": 4}}}),
        json!({"id": "minecraft:apple", "components": {"minecraft:food": {"nutrition": 4},
            "minecraft:consumable": {"consume_seconds": 1.6f32, "on_consume_effects": []}}}),
    );
    item(
        &v5125_default_sounds::FIXER,
        json!({"id": "minecraft:apple", "components": {"minecraft:consumable": {}}}),
        json!({"id": "minecraft:apple", "components":
            {"minecraft:consumable": {"sound": "minecraft:entity.generic.eat"}}}),
    );
}

#[test]
fn reshaped_components() {
    let stack = |components| json!({"id": "minecraft:stick", "components": components});
    item(
        &v4064_damage_resistant::FIXER,
        stack(json!({"minecraft:fire_resistant": {}})),
        stack(json!({"minecraft:damage_resistant": {"types": "#minecraft:is_fire"}})),
    );
    item(
        &v4175_components::FIXER,
        stack(json!({"minecraft:custom_model_data": 7})),
        stack(json!({"minecraft:custom_model_data": {"floats": [7.0]}})),
    );
    item(
        &v4307_tooltip_display::FIXER,
        stack(json!({"minecraft:enchantments": {"levels": {"a": 1}, "show_in_tooltip": false}})),
        stack(
            json!({"minecraft:enchantments": {"a": 1}, "minecraft:tooltip_display":
            {"hide_tooltip": 0, "hidden_components": ["minecraft:enchantments"]}}),
        ),
    );
    item(
        &v4649_trident_animation::FIXER,
        stack(json!({"minecraft:consumable": {"animation": "spear"}})),
        stack(json!({"minecraft:consumable": {"animation": "trident"}})),
    );
    item(
        &v4996_pot_decorations::FIXER,
        stack(json!({"minecraft:pot_decorations": ["a:b"]})),
        stack(json!({"minecraft:pot_decorations": {"back": {"id": "a:b"},
            "left": {"id": "minecraft:brick"}, "right": {"id": "minecraft:brick"},
            "front": {"id": "minecraft:brick"}}})),
    );
    item(
        &v5007_swing_animation::FIXER,
        stack(json!({"minecraft:swing_animation": {"duration": 6}})),
        stack(json!({"minecraft:attack_animation": {"duration": 6},
            "minecraft:interact_animation": {"duration": 6}})),
    );
    item(
        &v5014_block_transformer::FIXER,
        stack(json!({"minecraft:block_transformer": {}, "minecraft:damage": 1})),
        stack(json!({"minecraft:damage": 1})),
    );
}

#[test]
fn banners_buckets_and_maps() {
    let ominous = "{\"translate\":\"block.minecraft.ominous_banner\"}";
    item(
        &v4054_ominous_banner::FIXER,
        json!({"id": "minecraft:white_banner", "components": {"minecraft:item_name": ominous}}),
        json!({"id": "minecraft:white_banner", "components":
            {"minecraft:item_name": ominous, "minecraft:rarity": "uncommon"}}),
    );
    item(
        &v4299_bucket_variants::FIXER,
        json!({"id": "minecraft:axolotl_bucket",
            "components": {"minecraft:bucket_entity_data": {"Variant": 2_000_000}}}),
        json!({"id": "minecraft:axolotl_bucket", "components":
            {"minecraft:bucket_entity_data": {}, "minecraft:axolotl/variant": "lucy"}}),
    );
    item(
        &v5008_explorer_maps::FIXER,
        json!({"id": "minecraft:filled_map", "components": {"minecraft:map_color": 1,
            "minecraft:item_name": {"translate": "filled_map.mansion"},
            "minecraft:map_decorations": {"+": {"type": "minecraft:mansion"}}}}),
        json!({"id": "minecraft:woodland_explorer_map", "components":
            {"minecraft:map_decorations": {"+": {"type": "minecraft:mansion"}}}}),
    );
    item(
        &v5016_treasure_map::FIXER,
        json!({"id": "minecraft:map", "components":
            {"minecraft:item_name": {"translate": "filled_map.buried_treasure"}}}),
        json!({"id": "minecraft:map", "components":
            {"minecraft:item_name": {"translate": "item.minecraft.buried_treasure_map"}}}),
    );
}
