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

/// Old name, new name and type.
pub(super) const RULES: &[(&str, &str, Kind)] = &[
    (
        "allowEnteringNetherUsingPortals",
        "minecraft:allow_entering_nether_using_portals",
        Kind::Bool,
    ),
    (
        "announceAdvancements",
        "minecraft:show_advancement_messages",
        Kind::Bool,
    ),
    (
        "blockExplosionDropDecay",
        "minecraft:block_explosion_drop_decay",
        Kind::Bool,
    ),
    (
        "commandBlockOutput",
        "minecraft:command_block_output",
        Kind::Bool,
    ),
    (
        "enableCommandBlocks",
        "minecraft:command_blocks_work",
        Kind::Bool,
    ),
    (
        "commandBlocksEnabled",
        "minecraft:command_blocks_work",
        Kind::Bool,
    ),
    (
        "commandModificationBlockLimit",
        "minecraft:max_block_modifications",
        Kind::Int(1, i32::MAX),
    ),
    (
        "disableElytraMovementCheck",
        "minecraft:elytra_movement_check",
        Kind::NotBool,
    ),
    (
        "disablePlayerMovementCheck",
        "minecraft:player_movement_check",
        Kind::NotBool,
    ),
    ("disableRaids", "minecraft:raids", Kind::NotBool),
    ("doDaylightCycle", "minecraft:advance_time", Kind::Bool),
    ("doEntityDrops", "minecraft:entity_drops", Kind::Bool),
    (
        "doImmediateRespawn",
        "minecraft:immediate_respawn",
        Kind::Bool,
    ),
    ("doInsomnia", "minecraft:spawn_phantoms", Kind::Bool),
    (
        "doLimitedCrafting",
        "minecraft:limited_crafting",
        Kind::Bool,
    ),
    ("doMobLoot", "minecraft:mob_drops", Kind::Bool),
    ("doMobSpawning", "minecraft:spawn_mobs", Kind::Bool),
    ("doPatrolSpawning", "minecraft:spawn_patrols", Kind::Bool),
    ("doTileDrops", "minecraft:block_drops", Kind::Bool),
    (
        "doTraderSpawning",
        "minecraft:spawn_wandering_traders",
        Kind::Bool,
    ),
    ("doVinesSpread", "minecraft:spread_vines", Kind::Bool),
    ("doWardenSpawning", "minecraft:spawn_wardens", Kind::Bool),
    ("doWeatherCycle", "minecraft:advance_weather", Kind::Bool),
    ("drowningDamage", "minecraft:drowning_damage", Kind::Bool),
    (
        "enderPearlsVanishOnDeath",
        "minecraft:ender_pearls_vanish_on_death",
        Kind::Bool,
    ),
    ("fallDamage", "minecraft:fall_damage", Kind::Bool),
    ("fireDamage", "minecraft:fire_damage", Kind::Bool),
    (
        "forgiveDeadPlayers",
        "minecraft:forgive_dead_players",
        Kind::Bool,
    ),
    ("freezeDamage", "minecraft:freeze_damage", Kind::Bool),
    (
        "globalSoundEvents",
        "minecraft:global_sound_events",
        Kind::Bool,
    ),
    ("keepInventory", "minecraft:keep_inventory", Kind::Bool),
    (
        "lavaSourceConversion",
        "minecraft:lava_source_conversion",
        Kind::Bool,
    ),
    ("locatorBar", "minecraft:locator_bar", Kind::Bool),
    (
        "logAdminCommands",
        "minecraft:log_admin_commands",
        Kind::Bool,
    ),
    (
        "maxCommandChainLength",
        "minecraft:max_command_sequence_length",
        Kind::Int(0, i32::MAX),
    ),
    (
        "maxCommandForkCount",
        "minecraft:max_command_forks",
        Kind::Int(0, i32::MAX),
    ),
    (
        "maxEntityCramming",
        "minecraft:max_entity_cramming",
        Kind::Int(0, i32::MAX),
    ),
    (
        "minecartMaxSpeed",
        "minecraft:max_minecart_speed",
        Kind::Int(i32::MIN, i32::MAX),
    ),
    (
        "mobExplosionDropDecay",
        "minecraft:mob_explosion_drop_decay",
        Kind::Bool,
    ),
    ("mobGriefing", "minecraft:mob_griefing", Kind::Bool),
    (
        "naturalRegeneration",
        "minecraft:natural_health_regeneration",
        Kind::Bool,
    ),
    (
        "playersNetherPortalCreativeDelay",
        "minecraft:players_nether_portal_creative_delay",
        Kind::Int(0, i32::MAX),
    ),
    (
        "playersNetherPortalDefaultDelay",
        "minecraft:players_nether_portal_default_delay",
        Kind::Int(0, i32::MAX),
    ),
    (
        "playersSleepingPercentage",
        "minecraft:players_sleeping_percentage",
        Kind::Int(0, i32::MAX),
    ),
    (
        "projectilesCanBreakBlocks",
        "minecraft:projectiles_can_break_blocks",
        Kind::Bool,
    ),
    ("pvp", "minecraft:pvp", Kind::Bool),
    (
        "randomTickSpeed",
        "minecraft:random_tick_speed",
        Kind::Int(0, i32::MAX),
    ),
    (
        "reducedDebugInfo",
        "minecraft:reduced_debug_info",
        Kind::Bool,
    ),
    (
        "sendCommandFeedback",
        "minecraft:send_command_feedback",
        Kind::Bool,
    ),
    (
        "showDeathMessages",
        "minecraft:show_death_messages",
        Kind::Bool,
    ),
    (
        "snowAccumulationHeight",
        "minecraft:max_snow_accumulation_height",
        Kind::Int(0, 8),
    ),
    ("spawnMonsters", "minecraft:spawn_monsters", Kind::Bool),
    (
        "spawnRadius",
        "minecraft:respawn_radius",
        Kind::Int(i32::MIN, i32::MAX),
    ),
    (
        "spawnerBlocksEnabled",
        "minecraft:spawner_blocks_work",
        Kind::Bool,
    ),
    (
        "spectatorsGenerateChunks",
        "minecraft:spectators_generate_chunks",
        Kind::Bool,
    ),
    ("tntExplodes", "minecraft:tnt_explodes", Kind::Bool),
    (
        "tntExplosionDropDecay",
        "minecraft:tnt_explosion_drop_decay",
        Kind::Bool,
    ),
    ("universalAnger", "minecraft:universal_anger", Kind::Bool),
    (
        "waterSourceConversion",
        "minecraft:water_source_conversion",
        Kind::Bool,
    ),
];
