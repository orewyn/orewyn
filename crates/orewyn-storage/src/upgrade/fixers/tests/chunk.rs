//! The chunk steps.

use serde_json::json;

use super::chunk_step;
use crate::storage::upgrade::fixers::{
    v2970_structures, v3077_ignored_light, v3108_nether_end_blending, v3450_chunk_statuses,
    v3451_delete_light, v3692_short_grass, v4294_creaking_heart, v4305_test_block_mode,
    v5006_block_state_fields, v5009_blending_heights, v5013_merge_terrain, v5116_noise_biomes,
    v5122_blending, v5123_flowing_fluids, v5138_clear_heightmaps,
};

fn section(palette: &serde_json::Value) -> serde_json::Value {
    json!({"sections": [{"block_states": {"palette": palette}}]})
}

#[test]
fn renamed_blocks_change_in_palettes_and_ticks() {
    chunk_step(
        &v3692_short_grass::FIXER,
        &json!({"sections": [{"block_states": {"palette": [{"Name": "minecraft:grass"}]}}],
                "block_ticks": [{"i": "minecraft:grass"}, {"i": "minecraft:stone"}]}),
        &json!({"sections": [{"block_states": {"palette": [{"Name": "minecraft:short_grass"}]}}],
                "block_ticks": [{"i": "minecraft:short_grass"}, {"i": "minecraft:stone"}]}),
    );
}

#[test]
fn renamed_block_properties_change_their_value() {
    chunk_step(
        &v4294_creaking_heart::FIXER,
        &section(&json!([{"Name": "minecraft:creaking_heart", "Properties": {"active": "true"}}])),
        &section(&json!([{"Name": "minecraft:creaking_heart",
                          "Properties": {"creaking_heart_state": "awake"}}])),
    );
    chunk_step(
        &v4305_test_block_mode::FIXER,
        &section(
            &json!([{"Name": "minecraft:test_block", "Properties": {"test_block_mode": "log"}}]),
        ),
        &section(&json!([{"Name": "minecraft:test_block", "Properties": {"mode": "log"}}])),
    );
}

#[test]
fn block_states_get_the_new_field_names() {
    chunk_step(
        &v5006_block_state_fields::FIXER,
        &section(&json!([{"Name": "a:b", "Properties": {"x": "1"}}])),
        &section(&json!([{"id": "a:b", "properties": {"x": "1"}}])),
    );
}

#[test]
fn light_is_deleted_when_ignored_or_old() {
    let lit = |on| json!({"isLightOn": on, "sections": [{"Y": 0, "SkyLight": 1}]});
    chunk_step(&v3077_ignored_light::FIXER, &lit(true), &lit(true));
    chunk_step(
        &v3077_ignored_light::FIXER,
        &lit(false),
        &json!({"isLightOn": false, "sections": [{"Y": 0}]}),
    );
    chunk_step(
        &v3451_delete_light::FIXER,
        &lit(true),
        &json!({"sections": [{"Y": 0}]}),
    );
}

#[test]
fn structures_get_the_name_that_the_biomes_choose() {
    let chunk = |starts, references| {
        json!({"sections": [{"biomes": {"palette": ["minecraft:desert"]}}],
               "structures": {"starts": starts, "References": references}})
    };
    chunk_step(
        &v2970_structures::FIXER,
        &chunk(
            json!({"Village": {"id": "village"}, "Mansion": {"id": "INVALID"}}),
            json!({"village": {"$longs": [1]}, "endcity": {"$longs": [2]}}),
        ),
        &chunk(
            json!({"minecraft:village_desert": {"id": "minecraft:village_desert"}}),
            json!({"minecraft:village_desert": {"$longs": [1]}, "minecraft:end_city": {"$longs": [2]}}),
        ),
    );
}

#[test]
fn old_statuses_are_remapped_and_terrain_statuses_merged() {
    chunk_step(
        &v3450_chunk_statuses::FIXER,
        &json!({"Status": "minecraft:heightmaps"}),
        &json!({"Status": "minecraft:spawn"}),
    );
    chunk_step(
        &v5013_merge_terrain::FIXER,
        &json!({"Status": "minecraft:carvers", "Heightmaps": {}}),
        &json!({"Status": "minecraft:terrain", "Heightmaps": {}}),
    );
    chunk_step(
        &v5013_merge_terrain::FIXER,
        &json!({"Status": "minecraft:surface", "Heightmaps": {},
                "sections": [{"Y": 0, "biomes": 1, "block_states": 1}]}),
        &json!({"Status": "minecraft:biomes", "sections": [{"Y": 0, "biomes": 1}]}),
    );
}

#[test]
fn a_full_chunk_goes_back_to_its_noise_biomes() {
    chunk_step(
        &v5116_noise_biomes::FIXER,
        &json!({"Status": "minecraft:full", "sections": [{"biomes": 1}]}),
        &json!({"status": "minecraft:noise_biomes", "sections": [{"noise_biomes": 1}],
                "retrogen": {"statuses_to_rerun": ["minecraft:biomes"],
                             "target_status": "minecraft:full"}}),
    );
    chunk_step(
        &v5116_noise_biomes::FIXER,
        &json!({"Status": "minecraft:structure_starts"}),
        &json!({"status": "minecraft:structure_starts"}),
    );
}

#[test]
fn blending_data_follows_the_dimension_and_status() {
    let nether = json!({"yPos": 0, "blending_data": {}});
    chunk_step(
        &v3108_nether_end_blending::FIXER,
        &nether,
        &json!({"yPos": 0}),
    );
    chunk_step(
        &v5009_blending_heights::FIXER,
        &json!({"blending_data": {"heights": [1.5, f64::MAX]}}),
        &json!({"blending_data": {"heights": [{"$float": 1.5}, {"$float": f32::MAX}]}}),
    );
    chunk_step(
        &v5122_blending::FIXER,
        &json!({"yPos": -4, "status": "minecraft:full"}),
        &json!({"yPos": -4, "status": "minecraft:full",
                "blending_data": {"min_section": -4, "max_section": 20}}),
    );
}

#[test]
fn flowing_fluids_and_heightmaps() {
    chunk_step(
        &v5123_flowing_fluids::FIXER,
        &json!({"fluid_ticks": [{"i": "minecraft:flowing_water"}]}),
        &json!({"fluid_ticks": [{"i": "minecraft:water"}]}),
    );
    chunk_step(
        &v5138_clear_heightmaps::FIXER,
        &json!({"Heightmaps": {"WORLD_SURFACE": 1, "WORLD_SURFACE_WG": 2}}),
        &json!({"Heightmaps": {"WORLD_SURFACE_WG": 2}}),
    );
}
