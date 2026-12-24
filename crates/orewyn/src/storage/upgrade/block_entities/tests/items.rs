use serde_json::json;

use super::{block, item};
use crate::storage::upgrade::fixers::{
    v3094_goat_horn, v3209_spawn_egg, v3447_sherds, v3568_effects, v3692_short_grass_items,
    v3800_turtle_scute, v3803_sweeping_edge, v3813_block_pos, v3825_item_names,
    v4541_iron_chain_items, v5012_explorer_map_names,
};

#[test]
fn renamed_items_enchantments_and_blocks() {
    item(
        &v3800_turtle_scute::FIXER,
        json!({"id": "minecraft:scute"}),
        json!({"id": "minecraft:turtle_scute"}),
    );
    item(
        &v3803_sweeping_edge::FIXER,
        json!({"id": "minecraft:stick", "tag": {"Enchantments": [{"id": "minecraft:sweeping"}]}}),
        json!({"id": "minecraft:stick",
            "tag": {"Enchantments": [{"id": "minecraft:sweeping_edge"}]}}),
    );
    item(
        &v3692_short_grass_items::FIXER,
        json!({"id": "minecraft:grass", "tag": {"CanPlaceOn": ["grass[snowy=true]"]}}),
        json!({"id": "minecraft:short_grass",
            "tag": {"CanPlaceOn": ["minecraft:short_grass[snowy=true]"]}}),
    );
    item(
        &v4541_iron_chain_items::FIXER,
        json!({"id": "minecraft:chain", "components":
            {"minecraft:can_break": {"predicates": [{"blocks": "minecraft:chain"}]}}}),
        json!({"id": "minecraft:iron_chain", "components":
            {"minecraft:can_break": {"predicates": [{"blocks": "minecraft:iron_chain"}]}}}),
    );
    item(
        &v5012_explorer_map_names::FIXER,
        json!({"id": "minecraft:swamp_explorer_map"}),
        json!({"id": "minecraft:swamp_hut_map"}),
    );
    block(
        &v3447_sherds::FIXER,
        json!({"id": "minecraft:decorated_pot",
            "sherds": ["minecraft:skull_pottery_shard", "minecraft:brick"]}),
        json!({"id": "minecraft:decorated_pot",
            "sherds": ["minecraft:skull_pottery_sherd", "minecraft:brick"]}),
    );
}

#[test]
fn old_item_tags() {
    item(
        &v3094_goat_horn::FIXER,
        json!({"id": "minecraft:goat_horn", "tag": {"SoundVariant": 1}}),
        json!({"id": "minecraft:goat_horn",
            "tag": {"instrument": "minecraft:sing_goat_horn"}}),
    );
    item(
        &v3209_spawn_egg::FIXER,
        json!({"id": "minecraft:pig_spawn_egg", "tag": {"EntityTag": {"id": "cow"}}}),
        json!({"id": "minecraft:cow_spawn_egg", "tag": {"EntityTag": {"id": "cow"}}}),
    );
    item(
        &v3568_effects::FIXER,
        json!({"id": "minecraft:suspicious_stew",
            "tag": {"Effects": [{"EffectId": 2, "EffectDuration": 7}]}}),
        json!({"id": "minecraft:suspicious_stew",
            "tag": {"effects": [{"id": "minecraft:slowness", "duration": 7}]}}),
    );
    item(
        &v3813_block_pos::FIXER,
        json!({"id": "minecraft:compass", "tag": {"LodestonePos": {"X": 1, "Y": 2, "Z": 3}}}),
        json!({"id": "minecraft:compass", "tag": {"LodestonePos": [1, 2, 3]}}),
    );
    item(
        &v3825_item_names::FIXER,
        json!({"id": "minecraft:filled_map", "components":
            {"minecraft:custom_name": "{\"translate\":\"filled_map.monument\"}"}}),
        json!({"id": "minecraft:filled_map", "components":
            {"minecraft:item_name": "{\"translate\":\"filled_map.monument\"}"}}),
    );
}
