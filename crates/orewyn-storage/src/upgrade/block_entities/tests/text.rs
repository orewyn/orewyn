use serde_json::json;

use super::block;
use crate::storage::upgrade::fixers::{v4291_hover_and_flags, v4292_text_events, v4301_equipment};

#[test]
fn hover_click_and_flags() {
    block(
        &v4291_hover_and_flags::FIXER,
        json!({"id": "minecraft:chest", "CustomName": {"text": "a", "bold": "true",
            "hoverEvent": {"action": "show_text", "value": "b"}}}),
        json!({"id": "minecraft:chest", "CustomName": {"text": "a", "bold": 1,
            "hoverEvent": {"action": "show_text", "contents": "b"}}}),
    );
    block(
        &v4292_text_events::FIXER,
        json!({"id": "minecraft:sign", "front_text": {"messages": [{"text": "a",
            "clickEvent": {"action": "run_command", "value": "/say hi"},
            "hoverEvent": {"action": "show_text", "contents": "b"}}]}}),
        json!({"id": "minecraft:sign", "front_text": {"messages": [{"text": "a",
            "click_event": {"action": "run_command", "command": "/say hi"},
            "hover_event": {"action": "show_text", "value": "b"}}]}}),
    );
}

#[test]
fn a_spawned_mobs_equipment() {
    let sword = json!({"id": "minecraft:iron_sword"});
    let spawner = |entity| json!({"id": "minecraft:mob_spawner", "SpawnData": {"entity": entity}});
    block(
        &v4301_equipment::FIXER,
        spawner(json!({"id": "minecraft:zombie", "HandItems": [sword, {}]})),
        spawner(json!({"id": "minecraft:zombie", "equipment": {"mainhand": sword}})),
    );
}
