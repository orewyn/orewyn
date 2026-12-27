//! The `level.dat` steps.

use serde_json::json;

use super::level_step;
use crate::storage::upgrade::fixers::{
    v2967_structure_settings, v3440_level_renames, v3459_dragon_fight, v3692_short_grass,
    v4067_bundle_flag, v4290_boss_event_names, v4544_world_border, v4548_world_spawn,
    v4658_game_rules, v4766_world_clocks, v4771_level_split,
};

fn generator(g: &serde_json::Value) -> serde_json::Value {
    json!({"WorldGenSettings": {"dimensions": {"minecraft:overworld": {"generator": g}}}})
}

#[test]
fn structure_settings_are_one_map() {
    level_step(
        &v2967_structure_settings::FIXER,
        &generator(&json!({"settings": {"structures": {
            "stronghold": {"count": 1}, "structures": {"a:b": {"salt": 2}}}}})),
        &generator(&json!({"settings": {"structures": {
            "a:b": {"salt": 2, "type": "minecraft:random_spread"},
            "minecraft:stronghold": {"count": 1, "type": "minecraft:concentric_rings"}}}})),
    );
}

#[test]
fn flat_layers_presets_and_flags_are_renamed() {
    let layer = |b| generator(&json!({"settings": {"layers": [{"block": b}]}}));
    level_step(
        &v3692_short_grass::FIXER,
        &layer("minecraft:grass"),
        &layer("minecraft:short_grass"),
    );
    let preset =
        |p| generator(&json!({"biome_source": {"type": "minecraft:multi_noise", "preset": p}}));
    level_step(
        &v3440_level_renames::FIXER,
        &preset("minecraft:overworld_update_1_20"),
        &preset("minecraft:overworld"),
    );
    level_step(
        &v4067_bundle_flag::FIXER,
        &json!({"enabled_features": ["minecraft:vanilla", "minecraft:bundle"]}),
        &json!({"enabled_features": ["minecraft:vanilla"],
                "removed_features": ["minecraft:bundle"]}),
    );
}

#[test]
fn dragon_fight_and_boss_names() {
    level_step(
        &v3459_dragon_fight::FIXER,
        &json!({"DimensionData": {"1": {"DragonFight": {"ExitPortalLocation": {"X": 1, "Y": 2, "Z": 3}}}}}),
        &json!({"DimensionData": {"1": {"DragonFight": {"ExitPortalLocation": {"X": 1, "Y": 2, "Z": 3}}}},
                "DragonFight": {"ExitPortalLocation": {"$ints": [1, 2, 3]}}}),
    );
    level_step(
        &v4290_boss_event_names::FIXER,
        &json!({"CustomBossEvents": {"a:b": {"Name": "\"Boss\""}}}),
        &json!({"CustomBossEvents": {"a:b": {"Name": "Boss"}}}),
    );
}

#[test]
fn world_border_and_spawn_are_gathered() {
    level_step(
        &v4544_world_border::FIXER,
        &json!({"BorderSize": 100.0, "BorderWarningTime": 3.0}),
        &json!({"world_border": {"center_x": 0.0, "center_z": 0.0, "size": 100.0,
            "lerp_target": 0.0, "safe_zone": 5.0, "damage_per_block": 0.2,
            "lerp_time": {"$long": 0}, "warning_blocks": 5, "warning_time": 15}}),
    );
    level_step(
        &v4548_world_spawn::FIXER,
        &json!({"SpawnX": 1, "SpawnY": 2, "SpawnZ": 3, "SpawnAngle": {"$float": 9.0}}),
        &json!({"spawn": {"dimension": "minecraft:overworld", "pos": {"$ints": [1, 2, 3]},
            "yaw": {"$float": 9.0}, "pitch": {"$float": 0.0}}}),
    );
}

#[test]
fn game_rules_get_new_names_and_types() {
    level_step(
        &v4658_game_rules::FIXER,
        &json!({"GameRules": {"doFireTick": "false", "disableRaids": "false",
            "randomTickSpeed": "-4", "snowAccumulationHeight": "99", "mod:rule": "x"}}),
        &json!({"game_rules": {"minecraft:fire_spread_radius_around_player": 0,
            "minecraft:raids": true, "minecraft:random_tick_speed": 0,
            "minecraft:max_snow_accumulation_height": 8, "mod:rule": "x"}}),
    );
}

#[test]
fn level_dat_is_ready_for_the_split() {
    level_step(
        &v4766_world_clocks::FIXER,
        &json!({"DayTime": {"$long": 7}}),
        &json!({"world_clocks": {"minecraft:overworld": {"total_ticks": {"$long": 7}, "paused": false}}}),
    );
    level_step(
        &v4771_level_split::FIXER,
        &json!({"Difficulty": 3, "hardcore": true, "raining": true, "rainTime": 5,
            "DragonFight": {"DragonKilled": true, "IsRespawning": true},
            "WorldGenSettings": {"generate_features": true},
            "ScheduledEvents": [{"Name": "a", "TriggerTime": {"$long": 1},
                "Callback": {"Type": "minecraft:function", "Name": "a:f"}}]}),
        &json!({"difficulty_settings": {"difficulty": "hard", "hardcore": true, "locked": false},
            "dragon_fight": {"dragon_killed": true, "respawn_stage": "start", "respawn_time": 0},
            "wandering_trader_migration_data": {"spawn_delay": 24000, "spawn_chance": 25},
            "weather_data": {"clear_weather_time": 0, "rain_time": 5, "thunder_time": 0,
                "raining": true, "thundering": false},
            "world_gen_settings": {"generate_structures": true},
            "scheduled_events": {"events": [{"id": "a", "trigger_time": {"$long": 1},
                "callback": {"type": "minecraft:function", "id": "a:f"}}]}}),
    );
}
