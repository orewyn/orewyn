//! The steps, one module for each `DataVersion`. A new vanilla version adds a
//! file and a line here; it changes no other step.

mod blending;
mod block_property;
mod feature_flags;
mod game_rule_names;
mod level_split;
mod light;
mod structure_names;
mod v2967_structure_settings;
mod v2970_structures;
mod v3077_ignored_light;
mod v3084_game_events;
mod v3086_cat_variant;
mod v3087_frog_variant;
mod v3090_painting_fields;
mod v3093_goat_horns;
pub(crate) mod v3094_goat_horn;
mod v3097_cat_variant;
pub(crate) mod v3097_filtered_text;
mod v3108_nether_end_blending;
pub(crate) mod v3209_spawn_egg;
mod v3322_effect_duration;
pub(crate) mod v3438_archaeology;
mod v3439_sign_text;
mod v3440_level_renames;
pub(crate) mod v3447_sherds;
mod v3450_chunk_statuses;
mod v3451_delete_light;
mod v3459_dragon_fight;
pub(crate) mod v3564_sign_filtered;
pub(crate) mod v3568_effects;
mod v3683_primed_tnt;
mod v3685_arrow_item;
mod v3692_short_grass;
pub(crate) mod v3692_short_grass_items;
pub(crate) mod v3800_turtle_scute;
pub(crate) mod v3803_sweeping_edge;
mod v3808_horse_armor;
mod v3809_horse_inventory;
mod v3812_wolf_health;
pub(crate) mod v3813_block_pos;
mod v3814_jump_strength;
pub(crate) mod v3818_beehive_banner;
mod v3818_components;
mod v3818_entities;
pub(crate) mod v3820_profile;
pub(crate) mod v3825_item_names;
mod v3828_villager_trades;
pub(crate) mod v3833_empty_brushable_item;
mod v3939_update_1_21_flag;
pub(crate) mod v3945_attribute_modifier_ids;
pub(crate) mod v4054_ominous_banner;
pub(crate) mod v4055_attribute_ids;
pub(crate) mod v4059_consumable;
pub(crate) mod v4064_damage_resistant;
mod v4067_boat_split;
mod v4067_bundle_flag;
pub(crate) mod v4068_lock_predicate;
mod v4081_salmon_size;
mod v4173_tnt_fuse;
pub(crate) mod v4175_components;
pub(crate) mod v4176_invalid_lock;
mod v4180_winter_drop_flag;
pub(crate) mod v4181_furnace_times;
mod v4187_follow_range;
mod v4290_boss_event_names;
pub(crate) mod v4290_unflatten_text;
pub(crate) mod v4291_hover_and_flags;
pub(crate) mod v4292_text_events;
mod v4293_drop_chances;
mod v4294_creaking_heart;
mod v4296_cloud_duration;
pub(crate) mod v4299_bucket_variants;
mod v4300_saddle;
pub(crate) mod v4301_equipment;
mod v4303_fall_distance;
mod v4305_test_block_mode;
mod v4306_thrown_potion;
pub(crate) mod v4307_tooltip_display;
mod v4314_inline_block_pos;
mod v4420_cloud_particle;
mod v4424_locator_bar_flag;
mod v4424_locator_icon;
mod v4535_copper_golem;
mod v4537_delete_light;
mod v4541_iron_chain;
pub(crate) mod v4541_iron_chain_items;
mod v4544_world_border;
mod v4548_world_spawn;
pub(crate) mod v4649_trident_animation;
mod v4658_game_rules;
mod v4763_villager_data;
mod v4766_world_clocks;
mod v4771_level_split;
pub(crate) mod v4885_bed_block_entities;
pub(crate) mod v4888_name_tag;
pub(crate) mod v4996_pot_decorations;
pub(crate) mod v5002_sign_op_features;
mod v5006_block_state_fields;
pub(crate) mod v5007_swing_animation;
pub(crate) mod v5008_explorer_maps;
mod v5009_blending_heights;
pub(crate) mod v5012_explorer_map_names;
mod v5013_merge_terrain;
pub(crate) mod v5014_block_transformer;
pub(crate) mod v5016_treasure_map;
mod v5116_noise_biomes;
mod v5122_blending;
mod v5123_flowing_fluids;
pub(crate) mod v5125_default_sounds;
mod v5138_clear_heightmaps;

use crate::storage::upgrade::fixer::Fixer;

#[cfg(test)]
mod tests;

/// Every step, in `DataVersion` order.
pub(crate) const FIXERS: &[Fixer] = &[
    v2967_structure_settings::FIXER,
    v2970_structures::FIXER,
    v3077_ignored_light::FIXER,
    v3084_game_events::FIXER,
    v3086_cat_variant::FIXER,
    v3087_frog_variant::FIXER,
    v3090_painting_fields::FIXER,
    v3093_goat_horns::FIXER,
    v3094_goat_horn::FIXER,
    v3097_filtered_text::FIXER,
    v3097_cat_variant::FIXER,
    v3108_nether_end_blending::FIXER,
    v3209_spawn_egg::FIXER,
    v3322_effect_duration::FIXER,
    v3438_archaeology::FIXER,
    v3439_sign_text::FIXER,
    v3440_level_renames::FIXER,
    v3447_sherds::FIXER,
    v3450_chunk_statuses::FIXER,
    v3451_delete_light::FIXER,
    v3459_dragon_fight::FIXER,
    v3564_sign_filtered::FIXER,
    v3568_effects::FIXER,
    v3683_primed_tnt::FIXER,
    v3685_arrow_item::FIXER,
    v3692_short_grass::FIXER,
    v3692_short_grass_items::FIXER,
    v3800_turtle_scute::FIXER,
    v3803_sweeping_edge::FIXER,
    v3808_horse_armor::FIXER,
    v3809_horse_inventory::FIXER,
    v3812_wolf_health::FIXER,
    v3813_block_pos::FIXER,
    v3814_jump_strength::FIXER,
    v3818_beehive_banner::FIXER,
    v3818_entities::FIXER,
    v3818_components::FIXER,
    v3820_profile::FIXER,
    v3825_item_names::FIXER,
    v3828_villager_trades::FIXER,
    v3833_empty_brushable_item::FIXER,
    v3939_update_1_21_flag::FIXER,
    v3945_attribute_modifier_ids::FIXER,
    v4054_ominous_banner::FIXER,
    v4055_attribute_ids::FIXER,
    v4059_consumable::FIXER,
    v4064_damage_resistant::FIXER,
    v4067_bundle_flag::FIXER,
    v4067_boat_split::FIXER,
    v4068_lock_predicate::FIXER,
    v4081_salmon_size::FIXER,
    v4173_tnt_fuse::FIXER,
    v4175_components::FIXER,
    v4176_invalid_lock::FIXER,
    v4180_winter_drop_flag::FIXER,
    v4181_furnace_times::FIXER,
    v4187_follow_range::FIXER,
    v4290_boss_event_names::FIXER,
    v4290_unflatten_text::FIXER,
    v4291_hover_and_flags::FIXER,
    v4292_text_events::FIXER,
    v4293_drop_chances::FIXER,
    v4294_creaking_heart::FIXER,
    v4296_cloud_duration::FIXER,
    v4299_bucket_variants::FIXER,
    v4300_saddle::FIXER,
    v4301_equipment::FIXER,
    v4303_fall_distance::FIXER,
    v4305_test_block_mode::FIXER,
    v4306_thrown_potion::FIXER,
    v4307_tooltip_display::FIXER,
    v4314_inline_block_pos::FIXER,
    v4420_cloud_particle::FIXER,
    v4424_locator_bar_flag::FIXER,
    v4424_locator_icon::FIXER,
    v4535_copper_golem::FIXER,
    v4537_delete_light::FIXER,
    v4541_iron_chain::FIXER,
    v4541_iron_chain_items::FIXER,
    v4544_world_border::FIXER,
    v4548_world_spawn::FIXER,
    v4649_trident_animation::FIXER,
    v4658_game_rules::FIXER,
    v4763_villager_data::FIXER,
    v4766_world_clocks::FIXER,
    v4771_level_split::FIXER,
    v4885_bed_block_entities::FIXER,
    v4888_name_tag::FIXER,
    v4996_pot_decorations::FIXER,
    v5002_sign_op_features::FIXER,
    v5006_block_state_fields::FIXER,
    v5007_swing_animation::FIXER,
    v5008_explorer_maps::FIXER,
    v5009_blending_heights::FIXER,
    v5012_explorer_map_names::FIXER,
    v5013_merge_terrain::FIXER,
    v5014_block_transformer::FIXER,
    v5016_treasure_map::FIXER,
    v5116_noise_biomes::FIXER,
    v5122_blending::FIXER,
    v5123_flowing_fluids::FIXER,
    v5125_default_sounds::FIXER,
    v5138_clear_heightmaps::FIXER,
];
