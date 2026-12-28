//! The game rules of before 4658, their new names and their types.

/// How the text of an old rule is read.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    /// `true` or `false`.
    Bool,
    /// A rule whose sense is turned around.
    NotBool,
    /// A number, kept within the two bounds.
    Int(i32, i32),
}

/// Each row is an old name, the new name without `minecraft:` and the type.
macro_rules! rules {
    ($($old:literal => $new:literal: $kind:expr,)*) => {
        &[$(($old, concat!("minecraft:", $new), $kind)),*]
    };
}

/// Old name, new name and type.
pub(super) const RULES: &[(&str, &str, Kind)] = {
    use Kind::{Bool, Int, NotBool};
    rules! {
        "allowEnteringNetherUsingPortals" => "allow_entering_nether_using_portals": Bool,
        "announceAdvancements" => "show_advancement_messages": Bool,
        "blockExplosionDropDecay" => "block_explosion_drop_decay": Bool,
        "commandBlockOutput" => "command_block_output": Bool,
        "enableCommandBlocks" => "command_blocks_work": Bool,
        "commandBlocksEnabled" => "command_blocks_work": Bool,
        "commandModificationBlockLimit" => "max_block_modifications": Int(1, i32::MAX),
        "disableElytraMovementCheck" => "elytra_movement_check": NotBool,
        "disablePlayerMovementCheck" => "player_movement_check": NotBool,
        "disableRaids" => "raids": NotBool,
        "doDaylightCycle" => "advance_time": Bool,
        "doEntityDrops" => "entity_drops": Bool,
        "doImmediateRespawn" => "immediate_respawn": Bool,
        "doInsomnia" => "spawn_phantoms": Bool,
        "doLimitedCrafting" => "limited_crafting": Bool,
        "doMobLoot" => "mob_drops": Bool,
        "doMobSpawning" => "spawn_mobs": Bool,
        "doPatrolSpawning" => "spawn_patrols": Bool,
        "doTileDrops" => "block_drops": Bool,
        "doTraderSpawning" => "spawn_wandering_traders": Bool,
        "doVinesSpread" => "spread_vines": Bool,
        "doWardenSpawning" => "spawn_wardens": Bool,
        "doWeatherCycle" => "advance_weather": Bool,
        "drowningDamage" => "drowning_damage": Bool,
        "enderPearlsVanishOnDeath" => "ender_pearls_vanish_on_death": Bool,
        "fallDamage" => "fall_damage": Bool,
        "fireDamage" => "fire_damage": Bool,
        "forgiveDeadPlayers" => "forgive_dead_players": Bool,
        "freezeDamage" => "freeze_damage": Bool,
        "globalSoundEvents" => "global_sound_events": Bool,
        "keepInventory" => "keep_inventory": Bool,
        "lavaSourceConversion" => "lava_source_conversion": Bool,
        "locatorBar" => "locator_bar": Bool,
        "logAdminCommands" => "log_admin_commands": Bool,
        "maxCommandChainLength" => "max_command_sequence_length": Int(0, i32::MAX),
        "maxCommandForkCount" => "max_command_forks": Int(0, i32::MAX),
        "maxEntityCramming" => "max_entity_cramming": Int(0, i32::MAX),
        "minecartMaxSpeed" => "max_minecart_speed": Int(i32::MIN, i32::MAX),
        "mobExplosionDropDecay" => "mob_explosion_drop_decay": Bool,
        "mobGriefing" => "mob_griefing": Bool,
        "naturalRegeneration" => "natural_health_regeneration": Bool,
        "playersNetherPortalCreativeDelay" => "players_nether_portal_creative_delay": Int(0, i32::MAX),
        "playersNetherPortalDefaultDelay" => "players_nether_portal_default_delay": Int(0, i32::MAX),
        "playersSleepingPercentage" => "players_sleeping_percentage": Int(0, i32::MAX),
        "projectilesCanBreakBlocks" => "projectiles_can_break_blocks": Bool,
        "pvp" => "pvp": Bool,
        "randomTickSpeed" => "random_tick_speed": Int(0, i32::MAX),
        "reducedDebugInfo" => "reduced_debug_info": Bool,
        "sendCommandFeedback" => "send_command_feedback": Bool,
        "showDeathMessages" => "show_death_messages": Bool,
        "snowAccumulationHeight" => "max_snow_accumulation_height": Int(0, 8),
        "spawnMonsters" => "spawn_monsters": Bool,
        "spawnRadius" => "respawn_radius": Int(i32::MIN, i32::MAX),
        "spawnerBlocksEnabled" => "spawner_blocks_work": Bool,
        "spectatorsGenerateChunks" => "spectators_generate_chunks": Bool,
        "tntExplodes" => "tnt_explodes": Bool,
        "tntExplosionDropDecay" => "tnt_explosion_drop_decay": Bool,
        "universalAnger" => "universal_anger": Bool,
        "waterSourceConversion" => "water_source_conversion": Bool,
    }
};
