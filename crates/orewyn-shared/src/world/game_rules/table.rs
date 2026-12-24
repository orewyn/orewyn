//! Every game rule of vanilla 26.4.1, one line each: variant, typed key, ID path,
//! category, `[bool default]` or `[int default, min, max]`. The test
//! `tests/rules` of `orewyn-vanilla` compares this table with the recorded vanilla list.

use super::{BoolRule, BoundKey, Category, IntRule, RuleKind};

game_rules! {
    AdvanceTime ADVANCE_TIME "advance_time" Updates [bool true];
    AdvanceWeather ADVANCE_WEATHER "advance_weather" Updates [bool true];
    AllowEnteringNetherUsingPortals ALLOW_ENTERING_NETHER_USING_PORTALS "allow_entering_nether_using_portals" Misc [bool true];
    BlockDrops BLOCK_DROPS "block_drops" Drops [bool true];
    BlockExplosionDropDecay BLOCK_EXPLOSION_DROP_DECAY "block_explosion_drop_decay" Drops [bool true];
    CommandBlockOutput COMMAND_BLOCK_OUTPUT "command_block_output" Chat [bool true];
    CommandBlocksWork COMMAND_BLOCKS_WORK "command_blocks_work" Misc [bool true];
    DrowningDamage DROWNING_DAMAGE "drowning_damage" Player [bool true];
    ElytraMovementCheck ELYTRA_MOVEMENT_CHECK "elytra_movement_check" Player [bool true];
    EnderPearlsVanishOnDeath ENDER_PEARLS_VANISH_ON_DEATH "ender_pearls_vanish_on_death" Player [bool true];
    EntityDrops ENTITY_DROPS "entity_drops" Drops [bool true];
    FallDamage FALL_DAMAGE "fall_damage" Player [bool true];
    FireDamage FIRE_DAMAGE "fire_damage" Player [bool true];
    FireSpreadRadiusAroundPlayer FIRE_SPREAD_RADIUS_AROUND_PLAYER "fire_spread_radius_around_player" Updates [int 128, -1, i32::MAX];
    ForgiveDeadPlayers FORGIVE_DEAD_PLAYERS "forgive_dead_players" Mobs [bool true];
    FreezeDamage FREEZE_DAMAGE "freeze_damage" Player [bool true];
    GlobalSoundEvents GLOBAL_SOUND_EVENTS "global_sound_events" Misc [bool true];
    ImmediateRespawn IMMEDIATE_RESPAWN "immediate_respawn" Player [bool false];
    KeepInventory KEEP_INVENTORY "keep_inventory" Player [bool false];
    LavaSourceConversion LAVA_SOURCE_CONVERSION "lava_source_conversion" Updates [bool false];
    LimitedCrafting LIMITED_CRAFTING "limited_crafting" Player [bool false];
    LocatorBar LOCATOR_BAR "locator_bar" Player [bool true];
    LogAdminCommands LOG_ADMIN_COMMANDS "log_admin_commands" Chat [bool true];
    MaxBlockModifications MAX_BLOCK_MODIFICATIONS "max_block_modifications" Misc [int 32768, 1, i32::MAX];
    MaxCommandForks MAX_COMMAND_FORKS "max_command_forks" Misc [int 65536, 0, i32::MAX];
    MaxCommandSequenceLength MAX_COMMAND_SEQUENCE_LENGTH "max_command_sequence_length" Misc [int 65536, 0, i32::MAX];
    MaxEntityCramming MAX_ENTITY_CRAMMING "max_entity_cramming" Mobs [int 24, 0, i32::MAX];
    MaxMinecartSpeed MAX_MINECART_SPEED "max_minecart_speed" Misc [int 8, 1, 1000] experimental;
    MaxSnowAccumulationHeight MAX_SNOW_ACCUMULATION_HEIGHT "max_snow_accumulation_height" Updates [int 1, 0, 8];
    MobDrops MOB_DROPS "mob_drops" Drops [bool true];
    MobExplosionDropDecay MOB_EXPLOSION_DROP_DECAY "mob_explosion_drop_decay" Drops [bool true];
    MobGriefing MOB_GRIEFING "mob_griefing" Mobs [bool true];
    NaturalHealthRegeneration NATURAL_HEALTH_REGENERATION "natural_health_regeneration" Player [bool true];
    PlayerMovementCheck PLAYER_MOVEMENT_CHECK "player_movement_check" Player [bool true];
    PlayersNetherPortalCreativeDelay PLAYERS_NETHER_PORTAL_CREATIVE_DELAY "players_nether_portal_creative_delay" Player [int 0, 0, i32::MAX];
    PlayersNetherPortalDefaultDelay PLAYERS_NETHER_PORTAL_DEFAULT_DELAY "players_nether_portal_default_delay" Player [int 80, 0, i32::MAX];
    PlayersSleepingPercentage PLAYERS_SLEEPING_PERCENTAGE "players_sleeping_percentage" Player [int 100, 0, i32::MAX];
    ProjectilesCanBreakBlocks PROJECTILES_CAN_BREAK_BLOCKS "projectiles_can_break_blocks" Drops [bool true];
    Pvp PVP "pvp" Player [bool true];
    Raids RAIDS "raids" Mobs [bool true];
    RandomTickSpeed RANDOM_TICK_SPEED "random_tick_speed" Updates [int 3, 0, i32::MAX];
    ReducedDebugInfo REDUCED_DEBUG_INFO "reduced_debug_info" Misc [bool false];
    RespawnRadius RESPAWN_RADIUS "respawn_radius" Player [int 10, 0, i32::MAX];
    SendCommandFeedback SEND_COMMAND_FEEDBACK "send_command_feedback" Chat [bool true];
    ShowAdvancementMessages SHOW_ADVANCEMENT_MESSAGES "show_advancement_messages" Chat [bool true];
    ShowDeathMessages SHOW_DEATH_MESSAGES "show_death_messages" Chat [bool true];
    SpawnMobs SPAWN_MOBS "spawn_mobs" Spawning [bool true];
    SpawnMonsters SPAWN_MONSTERS "spawn_monsters" Spawning [bool true];
    SpawnPatrols SPAWN_PATROLS "spawn_patrols" Spawning [bool true];
    SpawnPhantoms SPAWN_PHANTOMS "spawn_phantoms" Spawning [bool true];
    SpawnWanderingTraders SPAWN_WANDERING_TRADERS "spawn_wandering_traders" Spawning [bool true];
    SpawnWardens SPAWN_WARDENS "spawn_wardens" Spawning [bool true];
    SpawnerBlocksWork SPAWNER_BLOCKS_WORK "spawner_blocks_work" Misc [bool true];
    SpectatorsGenerateChunks SPECTATORS_GENERATE_CHUNKS "spectators_generate_chunks" Player [bool true];
    SpreadVines SPREAD_VINES "spread_vines" Updates [bool true];
    TntExplodes TNT_EXPLODES "tnt_explodes" Misc [bool true];
    TntExplosionDropDecay TNT_EXPLOSION_DROP_DECAY "tnt_explosion_drop_decay" Drops [bool false];
    UniversalAnger UNIVERSAL_ANGER "universal_anger" Mobs [bool false];
    WaterSourceConversion WATER_SOURCE_CONVERSION "water_source_conversion" Updates [bool true];
}
