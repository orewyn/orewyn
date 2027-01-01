//! The event subscriptions of a manifest.

use super::refused;

#[test]
fn events_and_fields_must_exist() {
    assert!(refused("[events.\"orewyn:nope/x\"]").contains("unknown event"));
    assert!(refused("[events.\"orewyn:status/ping\"]\nsets = [\"colour\"]").contains("no field"));
}

#[test]
fn items_name_items_on_the_event_of_an_item_used_on_a_block() {
    let with = |event: &str, items: &str| {
        format!("[events.\"{event}\"]\nsets = [\"cancel\"]\nitems = {items}")
    };
    let on_block = "orewyn:player/use-item-on-block";
    let why = refused(&with(on_block, "[]"));
    assert!(why.contains("is empty"), "{why}");
    let why = refused(&with(on_block, "[\"honeycomb\"]"));
    assert!(why.contains("is not an item"), "{why}");
    for event in ["orewyn:player/use-item", "other:plugin/event"] {
        let why = refused(&with(event, "[\"minecraft:stick\"]"));
        assert!(why.contains("takes `items`"), "{event}: {why}");
    }
}

#[test]
fn blocks_name_blocks_on_the_event_of_an_item_used_on_a_block() {
    let with = |event: &str, blocks: &str| {
        format!("[events.\"{event}\"]\nsets = [\"cancel\"]\nblocks = {blocks}")
    };
    let on_block = "orewyn:player/use-item-on-block";
    let why = refused(&with(on_block, "[]"));
    assert!(why.contains("`blocks` is empty"), "{why}");
    let why = refused(&with(on_block, "[\"oak_log\"]"));
    assert!(why.contains("is not a block"), "{why}");
    let why = refused(&with("orewyn:player/use-item", "[\"minecraft:stone\"]"));
    assert!(why.contains("takes `blocks`"), "{why}");
}
