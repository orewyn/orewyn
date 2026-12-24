use serde_json::json;

use super::{block, item};
use crate::storage::upgrade::fixers::{
    v3097_filtered_text, v3438_archaeology, v3564_sign_filtered, v3568_effects, v3813_block_pos,
    v3818_beehive_banner, v3820_profile, v3825_item_names, v3833_empty_brushable_item,
    v3945_attribute_modifier_ids, v4068_lock_predicate, v4176_invalid_lock, v4181_furnace_times,
    v4885_bed_block_entities, v5002_sign_op_features,
};

#[test]
fn old_block_entity_fields() {
    block(
        &v3097_filtered_text::FIXER,
        json!({"id": "minecraft:sign", "Text1": "a", "FilteredText1": "b"}),
        json!({"id": "minecraft:sign", "Text1": "a"}),
    );
    block(
        &v3438_archaeology::FIXER,
        json!({"id": "minecraft:suspicious_sand", "loot_table": "t"}),
        json!({"id": "minecraft:brushable_block", "LootTable": "t"}),
    );
    block(
        &v3564_sign_filtered::FIXER,
        json!({"id": "minecraft:sign",
            "front_text": {"messages": ["a", "b"], "filtered_messages": ["{\"text\":\"\"}", "x"]}}),
        json!({"id": "minecraft:sign",
            "front_text": {"messages": ["a", "b"], "filtered_messages": ["a", "x"]}}),
    );
    block(
        &v3568_effects::FIXER,
        json!({"id": "minecraft:beacon", "Primary": 1, "Secondary": 0}),
        json!({"id": "minecraft:beacon", "primary_effect": "minecraft:speed"}),
    );
}

#[test]
fn positions_bees_and_banners() {
    block(
        &v3813_block_pos::FIXER,
        json!({"id": "minecraft:end_gateway", "ExitPortal": {"X": 1, "Y": 200, "Z": 3}}),
        json!({"id": "minecraft:end_gateway", "exit_portal": [1, 200, 3]}),
    );
    block(
        &v3818_beehive_banner::FIXER,
        json!({"id": "minecraft:beehive", "Bees": [{"TicksInHive": 1, "MinOccupationTicks": 2,
            "EntityData": {"id": "minecraft:bee"}}]}),
        json!({"id": "minecraft:beehive", "bees": [{"ticks_in_hive": 1, "min_ticks_in_hive": 2,
            "entity_data": {"id": "minecraft:bee"}}]}),
    );
    block(
        &v3818_beehive_banner::FIXER,
        json!({"id": "minecraft:banner", "Patterns": [{"Pattern": "bs", "Color": 14}]}),
        json!({"id": "minecraft:banner",
            "patterns": [{"pattern": "minecraft:stripe_bottom", "color": "red"}]}),
    );
    block(
        &v3820_profile::FIXER,
        json!({"id": "minecraft:skull", "SkullOwner": {"Name": "Notch",
            "Properties": {"textures": [{"Value": "v", "Signature": "s"}]}}}),
        json!({"id": "minecraft:skull", "profile": {"name": "Notch",
            "properties": [{"name": "textures", "value": "v", "signature": "s"}]}}),
    );
}

#[test]
fn spawners_jukeboxes_locks_and_furnaces() {
    block(
        &v3825_item_names::FIXER,
        json!({"id": "minecraft:trial_spawner", "spawn_range": 3, "required_player_range": 14}),
        json!({"id": "minecraft:trial_spawner", "required_player_range": 14,
            "normal_config": {"spawn_range": 3}}),
    );
    block(
        &v3833_empty_brushable_item::FIXER,
        json!({"id": "minecraft:brushable_block", "item": {"id": "minecraft:air", "count": 0}}),
        json!({"id": "minecraft:brushable_block"}),
    );
    block(
        &v3945_attribute_modifier_ids::FIXER,
        json!({"id": "minecraft:jukebox", "IsPlaying": 1, "TickCount": 90, "RecordStartTick": 50}),
        json!({"id": "minecraft:jukebox", "ticks_since_song_started": 40}),
    );
    block(
        &v4068_lock_predicate::FIXER,
        json!({"id": "minecraft:chest", "Lock": "key"}),
        json!({"id": "minecraft:chest",
            "lock": {"components": {"minecraft:custom_name": "\"key\""}}}),
    );
    block(
        &v4176_invalid_lock::FIXER,
        json!({"id": "minecraft:chest",
            "lock": {"components": {"minecraft:custom_name": "\"\""}}}),
        json!({"id": "minecraft:chest"}),
    );
    block(
        &v4181_furnace_times::FIXER,
        json!({"id": "minecraft:furnace", "BurnTime": 5, "CookTime": 1, "CookTimeTotal": 200}),
        json!({"id": "minecraft:furnace", "lit_time_remaining": 5, "lit_total_time": 5,
            "cooking_time_spent": 1, "cooking_total_time": 200}),
    );
    block(
        &v5002_sign_op_features::FIXER,
        json!({"id": "minecraft:hanging_sign"}),
        json!({"id": "minecraft:hanging_sign", "allow_op_features": 1}),
    );
}

#[test]
fn a_bed_block_entity_leaves_items() {
    item(
        &v4885_bed_block_entities::FIXER,
        json!({"id": "minecraft:red_bed",
            "components": {"minecraft:block_entity_data": {"id": "minecraft:bed"}}}),
        json!({"id": "minecraft:red_bed", "components": {}}),
    );
}
