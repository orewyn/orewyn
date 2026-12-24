//! The entity steps.

use serde_json::{Value, json};

use super::{nbt, sorted, tag};
use crate::protocol::Nbt;
use crate::storage::upgrade::block_entities::apply_entity;
use crate::storage::upgrade::fixers::*;

#[expect(clippy::needless_pass_by_value, reason = "`json!` makes values")]
fn step(fixer: &Fixer, before: Value, after: Value) {
    let mut data = nbt(&before);
    apply_entity(fixer, &mut data).unwrap();
    let got = sorted(&Nbt::Compound(data));
    assert_eq!(got, sorted(&tag(&after)), "{}", fixer.name);
}

#[test]
fn variants_and_painting_fields() {
    step(
        &v3086_cat_variant::FIXER,
        json!({"id": "minecraft:cat", "CatType": 3}),
        json!({"id": "minecraft:cat", "variant": "minecraft:siamese"}),
    );
    step(
        &v3087_frog_variant::FIXER,
        json!({"id": "minecraft:frog", "Variant": 2}),
        json!({"id": "minecraft:frog", "variant": "minecraft:cold"}),
    );
    step(
        &v3090_painting_fields::FIXER,
        json!({"id": "minecraft:painting", "Motive": "minecraft:kebab", "Facing": 1}),
        json!({"id": "minecraft:painting", "variant": "minecraft:kebab", "facing": 1}),
    );
    step(
        &v3097_cat_variant::FIXER,
        json!({"id": "minecraft:cat", "variant": "minecraft:british"}),
        json!({"id": "minecraft:cat", "variant": "minecraft:british_shorthair"}),
    );
}

#[test]
fn effects_get_names() {
    step(
        &v3568_effects::FIXER,
        json!({"id": "minecraft:mooshroom", "EffectId": 1, "EffectDuration": 20,
               "ActiveEffects": [{"Id": 19, "Duration": 5}]}),
        json!({"id": "minecraft:mooshroom",
               "stew_effects": [{"id": "minecraft:speed", "duration": 20}],
               "active_effects": [{"id": "minecraft:poison", "duration": 5}]}),
    );
}

#[test]
fn arrows_hold_a_stack_and_tnt_a_block() {
    step(
        &v3685_arrow_item::FIXER,
        json!({"id": "minecraft:arrow", "Potion": "minecraft:poison"}),
        json!({"id": "minecraft:arrow", "Potion": "minecraft:poison",
               "item": {"id": "minecraft:tipped_arrow", "Count": 1}}),
    );
    step(
        &v3818_entities::FIXER,
        json!({"id": "minecraft:arrow", "Potion": "minecraft:poison",
               "item": {"id": "minecraft:tipped_arrow"}}),
        json!({"id": "minecraft:arrow",
               "item": {"id": "minecraft:tipped_arrow", "tag": {"Potion": "minecraft:poison"}}}),
    );
    step(
        &v3683_primed_tnt::FIXER,
        json!({"id": "minecraft:tnt", "Fuse": 40}),
        json!({"id": "minecraft:tnt", "Fuse": 40, "fuse": 40,
               "block_state": {"Name": "minecraft:tnt"}}),
    );
}

#[test]
fn cloud_particles_and_potions_become_compounds() {
    step(
        &v3818_entities::FIXER,
        json!({"id": "minecraft:area_effect_cloud", "Color": 5,
               "Particle": "block minecraft:oak_log[axis=y]"}),
        json!({"id": "minecraft:area_effect_cloud", "potion_contents": {"custom_color": 5},
               "Particle": {"type": "minecraft:block",
                   "block_state": {"Name": "minecraft:oak_log", "Properties": {"axis": "y"}}}}),
    );
    step(
        &v3818_entities::FIXER,
        json!({"id": "minecraft:area_effect_cloud", "Particle": "sculk_charge 1.5"}),
        json!({"id": "minecraft:area_effect_cloud",
               "Particle": {"type": "minecraft:sculk_charge", "roll": {"$float": 1.5}}}),
    );
}

#[test]
fn horses_wear_body_armor_and_saddles() {
    step(
        &v3808_horse_armor::FIXER,
        json!({"id": "minecraft:llama", "DecorItem": {"id": "minecraft:red_carpet"}}),
        json!({"id": "minecraft:llama", "body_armor_item": {"id": "minecraft:red_carpet"},
               "body_armor_drop_chance": {"$float": 2.0}}),
    );
    step(
        &v4300_saddle::FIXER,
        json!({"id": "minecraft:pig", "Saddle": true}),
        json!({"id": "minecraft:pig", "saddle": {"id": "minecraft:saddle", "count": 1},
               "drop_chances": {"saddle": {"$float": 2.0}}}),
    );
    step(
        &v4301_equipment::FIXER,
        json!({"id": "minecraft:pig", "saddle": {"id": "minecraft:saddle"}}),
        json!({"id": "minecraft:pig", "equipment": {"saddle": {"id": "minecraft:saddle"}}}),
    );
}

#[test]
fn modifiers_of_an_entity_get_ids() {
    step(
        &v3945_attribute_modifier_ids::FIXER,
        json!({"id": "minecraft:zombie", "Attributes": [{"Name": "a", "Base": 1.5,
               "Modifiers": [{"UUID": {"$ints": [0, 0, 0, 1]}, "Name": "Random spawn bonus",
                              "Amount": 0.5, "Operation": 1}]}]}),
        json!({"id": "minecraft:zombie", "attributes": [{"id": "a", "base": 1.5,
               "modifiers": [{"id": "minecraft:random_spawn_bonus", "amount": 0.5,
                              "operation": "add_multiplied_base"}]}]}),
    );
}

#[test]
fn boats_and_potions_split() {
    step(
        &v4067_boat_split::FIXER,
        json!({"id": "minecraft:chest_boat", "Type": "bamboo"}),
        json!({"id": "minecraft:bamboo_chest_raft"}),
    );
    step(
        &v4306_thrown_potion::FIXER,
        json!({"id": "minecraft:potion", "Item": {"id": "minecraft:lingering_potion"}}),
        json!({"id": "minecraft:lingering_potion", "Item": {"id": "minecraft:lingering_potion"}}),
    );
}

#[test]
fn drop_chances_and_positions() {
    step(
        &v4293_drop_chances::FIXER,
        json!({"id": "minecraft:zombie",
               "HandDropChances": [{"$float": 2.0}, {"$float": 0.085}]}),
        json!({"id": "minecraft:zombie", "drop_chances": {"mainhand": {"$float": 2.0}}}),
    );
    step(
        &v3813_block_pos::FIXER,
        json!({"id": "minecraft:bee", "HivePos": {"X": 1, "Y": 2, "Z": 3}}),
        json!({"id": "minecraft:bee", "hive_pos": {"$ints": [1, 2, 3]}}),
    );
    step(
        &v4314_inline_block_pos::FIXER,
        json!({"id": "minecraft:item_frame", "TileX": 1, "TileY": 2, "TileZ": 3}),
        json!({"id": "minecraft:item_frame", "block_pos": {"$ints": [1, 2, 3]}}),
    );
}

/// Block renames and the entity steps reach entities in every place.
#[test]
fn block_states_and_passengers_are_reached() {
    step(
        &v4541_iron_chain::FIXER,
        json!({"id": "minecraft:pig", "Passengers": [
               {"id": "minecraft:block_display", "block_state": {"Name": "minecraft:chain"}}]}),
        json!({"id": "minecraft:pig", "Passengers": [
               {"id": "minecraft:block_display", "block_state": {"Name": "minecraft:iron_chain"}}]}),
    );
    step(
        &v5006_block_state_fields::FIXER,
        json!({"id": "minecraft:enderman", "carriedBlockState": {"Name": "minecraft:dirt"}}),
        json!({"id": "minecraft:enderman", "carriedBlockState": {"id": "minecraft:dirt"}}),
    );
    step(
        &v4081_salmon_size::FIXER,
        json!({"id": "minecraft:spawner_minecart",
               "SpawnData": {"entity": {"id": "minecraft:salmon"}}}),
        json!({"id": "minecraft:spawner_minecart",
               "SpawnData": {"entity": {"id": "minecraft:salmon", "type": "medium"}}}),
    );
}
