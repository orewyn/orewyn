//! Every deed earns the advancement that waits for it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_shared::world::BiomeRegistry;
use serde_json::{Value, json};

use super::facts::events;
use crate::model::item::ItemData;
use crate::model::{BlockDeed, Deed, DeedBlock, DeedBlow, DeedEntity, DeedItem, Doer, Whereabouts};
use crate::vanilla::progress::predicate::NoExternal;
use crate::vanilla::progress::{Catalogue, Id, Progress, Tags, Timestamp};

fn here(dimension: &str, x: f64) -> Whereabouts {
    Whereabouts {
        position: [x, 64.0, 0.0],
        biome: Some(0),
        dimension: dimension.to_owned(),
        structures: Vec::new(),
    }
}

fn stack(name: &str) -> DeedItem {
    DeedItem {
        name: format!("minecraft:{name}"),
        count: 1,
        ..DeedItem::default()
    }
}

/// Whether `deed` completes an advancement with this one criterion.
fn earns(trigger: &str, conditions: &Value, deed: &Deed) -> bool {
    let file = json!({ "criteria": { "c": {
        "trigger": format!("minecraft:{trigger}"),
        "conditions": conditions,
    } } });
    let id = Id::parse("test:one").unwrap();
    let catalogue = Catalogue::from_json([(id, file)], &Tags::default()).unwrap();
    let mut progress = Progress::new(&catalogue);
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".to_owned()]);
    let mut equipment: [Option<DeedItem>; 6] = Default::default();
    equipment[5] = Some(stack("leather_boots"));
    let doer = Doer {
        at: here("minecraft:overworld", 800.0),
        equipment,
        stepping_on: None,
        vehicle: None,
    };
    events(&biomes, &ItemData::default(), &doer, deed)
        .iter()
        .any(|event| {
            let at = Timestamp::utc(0);
            let outcome = progress.handle(&catalogue, event, at, &NoExternal);
            !outcome.completed.is_empty()
        })
}

fn placed(how: BlockDeed) -> Deed {
    Deed::Block {
        how,
        block: DeedBlock {
            name: "minecraft:wheat".to_owned(),
            state: vec![("age".to_owned(), "0".to_owned())],
        },
        at: here("minecraft:overworld", 1.0),
        tool: Some(stack("wheat_seeds")),
        smokey: false,
    }
}

#[test]
fn the_second_tells_of_the_tick_and_the_place() {
    assert!(earns("tick", &json!({}), &Deed::Second));
    assert!(earns("slept_in_bed", &json!({}), &Deed::SleptInBed));
    let plains = json!({ "player": [{
        "type": "minecraft:entity_properties",
        "entity": "this",
        "predicate": {
            "minecraft:location": { "biomes": "minecraft:plains" },
            "minecraft:equipment": { "feet": { "items": "minecraft:leather_boots" } },
        },
    }] });
    assert!(earns("location", &plains, &Deed::Second));
}

#[test]
fn an_inventory_change_is_checked_against_the_whole_inventory() {
    let deed = Deed::Inventory {
        changed: stack("stick"),
        items: vec![stack("stick"), stack("stone")],
        slots: [2, 0, 39],
    };
    let both = json!({ "items": [{ "items": "minecraft:stick" }, { "items": "minecraft:stone" }] });
    assert!(earns("inventory_changed", &both, &deed));
    let slots = json!({ "slots": { "occupied": { "min": 2 } } });
    assert!(earns("inventory_changed", &slots, &deed));
    let other = json!({ "items": [{ "items": "minecraft:dirt" }] });
    assert!(!earns("inventory_changed", &other, &deed));
}

#[test]
fn each_way_of_using_a_block_is_a_trigger_of_its_own() {
    let location = json!({ "location": [
        { "type": "minecraft:match_block", "blocks": "minecraft:wheat", "state": { "age": "0" } },
        { "type": "minecraft:match_tool", "predicate": { "items": "minecraft:wheat_seeds" } },
    ] });
    for (how, trigger) in [
        (BlockDeed::Placed, "placed_block"),
        (BlockDeed::ItemUsedOn, "item_used_on_block"),
        (BlockDeed::Used, "any_block_use"),
        (BlockDeed::UsedWithoutItem, "default_block_use"),
    ] {
        assert!(earns(trigger, &location, &placed(how)), "{trigger}");
    }
}

#[test]
fn moves_between_places_and_blocks_earn() {
    let water = Deed::Entered(DeedBlock {
        name: "minecraft:water".to_owned(),
        state: Vec::new(),
    });
    let block = json!({ "blocks": "minecraft:water" });
    assert!(earns("enter_block", &block, &water));
    let changed = Deed::ChangedDimension {
        from: "minecraft:the_nether".to_owned(),
        to: "minecraft:overworld".to_owned(),
    };
    let to = json!({ "from": "minecraft:the_nether", "to": "minecraft:overworld" });
    assert!(earns("changed_dimension", &to, &changed));
    let travel = Deed::NetherTravel {
        start: here("minecraft:overworld", 0.0),
    };
    let far = json!({ "distance": { "horizontal": { "min": 700.0 } } });
    assert!(earns("nether_travel", &far, &travel));
}

#[test]
fn items_loot_and_recipes_earn() {
    let bucket = Deed::FilledBucket(stack("cod_bucket"));
    let item = json!({ "item": { "items": "minecraft:cod_bucket" } });
    assert!(earns("filled_bucket", &item, &bucket));
    let wear = Deed::Durability {
        item: stack("iron_pickaxe"),
        left: 100,
        delta: -1,
    };
    let range = json!({ "durability": { "max": 100 }, "delta": { "max": -1 } });
    assert!(earns("item_durability_changed", &range, &wear));
    let loot = Deed::ContainerLoot("minecraft:chests/bastion_other".to_owned());
    let table = json!({ "loot_tables": "minecraft:chests/bastion_other" });
    assert!(earns("player_generates_container_loot", &table, &loot));
    let recipe = json!({ "recipes": "minecraft:stick" });
    let crafted = Deed::Crafted {
        recipe: "minecraft:stick".to_owned(),
        ingredients: Vec::new(),
    };
    assert!(earns("recipe_crafted", &recipe, &crafted));
    let unlocked = Deed::Unlocked("minecraft:stick".to_owned());
    let recipe = json!({ "recipes": "minecraft:stick" });
    assert!(earns("recipe_unlocked", &recipe, &unlocked));
}

#[test]
fn a_blow_between_players_earns_for_both() {
    let hit = |struck| Deed::Hit {
        struck,
        dealt: 7.0,
        taken: 5.0,
        blocked: true,
        blow: DeedBlow {
            kind: "minecraft:arrow".to_owned(),
            source: Some("minecraft:player".to_owned()),
            direct: Some("minecraft:arrow".to_owned()),
        },
    };
    let strong = json!({ "damage": { "dealt": { "min": 7.0 } } });
    let bob = DeedEntity {
        kind: "minecraft:player".to_owned(),
        at: here("minecraft:overworld", 800.0),
        baby: false,
        equipment: Default::default(),
        variant: None,
    };
    let struck = Some(Box::new(bob));
    assert!(earns("player_hurt_entity", &strong, &hit(struck)));
    assert!(earns("entity_hurt_player", &strong, &hit(None)));
    let blocked = json!({ "damage": { "blocked": true } });
    assert!(earns("entity_hurt_player", &blocked, &hit(None)));
    let unblocked = json!({ "damage": { "blocked": false } });
    assert!(!earns("entity_hurt_player", &unblocked, &hit(None)));
}

#[test]
fn what_a_rod_brings_in_earns() {
    let caught = Deed::Fished {
        rod: stack("fishing_rod"),
        item: Some(stack("cod")),
    };
    let conditions = json!({
        "item": { "items": "minecraft:cod" },
        "rod": { "items": "minecraft:fishing_rod" },
    });
    assert!(earns("fishing_rod_hooked", &conditions, &caught));
    let empty = Deed::Fished {
        rod: stack("fishing_rod"),
        item: None,
    };
    assert!(!earns("fishing_rod_hooked", &conditions, &empty));
}

#[test]
fn a_held_item_tells_of_its_use() {
    let spyglass = json!({ "item": { "items": "minecraft:spyglass" } });
    let used = |name| Deed::UsingItem {
        item: stack(name),
        looking_at: None,
    };
    assert!(earns("using_item", &spyglass, &used("spyglass")));
    assert!(!earns("using_item", &spyglass, &used("goat_horn")));
}
