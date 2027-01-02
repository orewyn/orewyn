//! The host contracts that there are, the permission of each and which only read.

/// The contract of the blocks of a claim, which the linker answers with the level of the call.
pub const LEVEL: &str = "host:blocks/level";

/// The contract of the facts of blocks and items.
pub const REGISTRY: &str = "host:registry/read";

/// The contract that the linker answers with the queue of the plugin.
pub const DATABASE: &str = "host:database/query";

/// The contract that the linker answers with the search thread.
pub const STRUCTURES: &str = "host:structures/query";

/// The contract that the linker answers with the structures that structure blocks saved.
pub const SAVED_STRUCTURES: &str = "host:structures/saved";

/// The contract that the linker answers with the render thread.
pub const IMAGES: &str = "host:images/render";
/// The contract that the linker answers with the telemetry of the plugin.
pub const TELEMETRY: &str = "host:telemetry/write";
/// The contract that the linker answers with the background jobs of the plugin.
pub const JOBS: &str = "host:jobs/run";

/// The contract that the linker answers with the link to the service instance. Its
/// permission is the manifest's `cluster-services`, not an entry of [`HOST_CONTRACTS`].
pub const CLUSTER: &str = "host:cluster/services";

/// The contract that the linker answers with the profile service.
pub const PROFILES: &str = "host:profiles/lookup";
/// The contract of the cache that the copies of a plugin share.
pub const CACHE: &str = "host:cache/shared";
/// The contract that the linker answers with the extracted vanilla data.
pub const VANILLA_DATA: &str = "host:vanilla-data/files";
/// The contract that the linker answers with the files of the data packs.
pub const DATA_PACKS: &str = "host:data-packs/files";
/// The host contract that lists, switches and reloads the data packs.
pub const DATA_PACKS_MANAGE: &str = "host:data-packs/manage";
/// The contract of the old chunks that a generator blends with.
pub const OLD_CHUNKS: &str = "host:old-chunks/read";
/// The contract that sends HTTP requests.
pub const HTTP_SEND: &str = "host:http/send";

/// The contract that the linker answers with the facts of the instance.
pub const INSTANCE: &str = "host:instance/read";

/// The contract of the view that a plugin reads.
pub const VIEWS: &str = "host:views/read";

/// Each host contract with the permission that its manifest must ask for.
pub const HOST_CONTRACTS: &[(&str, &str)] = &[
    ("host:log/log", "host:log/write"),
    (TELEMETRY, "host:telemetry/write"),
    ("host:worlds/read", "host:worlds/read"),
    ("host:worlds/manage", "host:worlds/manage"),
    ("host:players/read", "host:players/read"),
    ("host:players/message", "host:players/message"),
    ("host:chat/moderate", "host:chat/moderate"),
    ("host:players/state", "host:players/state"),
    ("host:players/change", "host:players/change"),
    ("host:players/nickname", "host:players/nickname"),
    ("host:players/skin", "host:players/skin"),
    ("host:schedule/timers", "host:schedule/timers"),
    ("host:commands/run", "host:commands/run"),
    ("host:tests/run", "host:tests/run"),
    ("host:clients/read", "host:clients/read"),
    ("host:clients/manage", "host:clients/manage"),
    ("host:settings/read", "host:settings/read"),
    ("host:settings/write", "host:settings/write"),
    ("host:display/write", "host:display/write"),
    ("host:dialogs/write", "host:dialogs/write"),
    ("host:resource-packs/write", "host:resource-packs/write"),
    ("host:menus/write", "host:menus/write"),
    ("host:inventory/read", "host:inventory/read"),
    ("host:inventory/write", "host:inventory/write"),
    ("host:maps/write", "host:maps/write"),
    ("host:npcs/write", "host:npcs/write"),
    ("host:entities/read", "host:entities/read"),
    ("host:entities/write", "host:entities/write"),
    ("host:entities/any", "host:entities/any"),
    ("host:nbt/read", "host:nbt/read"),
    ("host:nbt/write", "host:nbt/write"),
    ("host:nbt/player-read", "host:nbt/player-read"),
    ("host:nbt/player-write", "host:nbt/player-write"),
    ("host:nbt/path", "host:registry/read"),
    ("host:blocks/read", "host:blocks/read"),
    ("host:blocks/write", "host:blocks/write"),
    (LEVEL, "host:blocks/behaviour"),
    ("host:loot/tables", "host:loot/write"),
    ("host:recipes/edit", "host:recipes/write"),
    ("host:recipes/read", "host:recipes/read"),
    ("host:advancements/tree", "host:advancements/write"),
    ("host:advancements/read", "host:advancements/read"),
    ("host:progress/read", "host:progress/read"),
    ("host:progress/write", "host:progress/write"),
    (REGISTRY, "host:registry/read"),
    (CACHE, "host:cache/use"),
    (VANILLA_DATA, "host:vanilla-data/read"),
    (OLD_CHUNKS, "host:old-chunks/read"),
    (DATA_PACKS, "host:data-packs/read"),
    (DATA_PACKS_MANAGE, "host:data-packs/manage"),
    ("host:templates/write", "host:templates/write"),
    ("host:access/read", "host:access/read"),
    ("host:access/write", "host:access/write"),
    ("host:permissions/read", "host:permissions/read"),
    ("host:permissions/write", "host:permissions/write"),
    ("host:saved-worlds/manage", "host:saved-worlds/manage"),
    ("host:saved-worlds/delete", "host:saved-worlds/delete"),
    ("host:storage/write", "host:storage/write"),
    (DATABASE, "host:database/use"),
    (STRUCTURES, "host:structures/read"),
    (SAVED_STRUCTURES, "host:structures/read"),
    (IMAGES, "host:images/render"),
    (JOBS, "host:jobs/run"),
    (PROFILES, "host:profiles/read"),
    ("host:paths/query", "host:paths/find"),
    ("host:sensors/query", "host:sensors/read"),
    ("host:vibrations/listen", "host:vibrations/read"),
    ("host:vibrations/emit", "host:vibrations/write"),
    ("host:mobs/ground", "host:mobs/ground"),
    ("host:rays/query", "host:rays/read"),
    ("host:http/serve", "host:http/serve"),
    (HTTP_SEND, "host:http/send"),
    (INSTANCE, "host:instance/read"),
    ("host:instance/manage", "host:instance/manage"),
    ("host:instance/operate", "host:instance/operate"),
    ("host:instance/backups", "host:instance/backups"),
    ("host:instance/pregeneration", "host:instance/pregeneration"),
    ("host:instance/profiler", "host:instance/profiler"),
    (VIEWS, "host:views/read"),
    ("host:data/read", "host:data/read"),
    ("host:data/write", "host:data/write"),
    ("host:placeholders/read", "host:placeholders/read"),
    ("host:placeholders/write", "host:placeholders/write"),
    ("host:scoreboard/read", "host:scoreboard/read"),
    ("host:scoreboard/write", "host:scoreboard/write"),
];

/// Whether a host contract function only reads. Decide may call these.
#[must_use]
pub fn read_only(contract: &str, function: &str) -> bool {
    if contract == "host:blocks/read"
        && matches!(
            function,
            "fetch" | "find-points" | "locate-biome" | "locate-point" | "fetch-biomes"
        )
    {
        return false;
    }
    // Queued for the end of the tick, and answered later.
    if contract == "host:blocks/write" && matches!(function, "bone-meal" | "grow-tree") {
        return false;
    }
    if contract == "host:inventory/read" && function == "slots" {
        return false;
    }
    if contract == "host:menus/write" {
        return function == "slot-items";
    }
    if contract == "host:entities/any" {
        return matches!(
            function,
            "tags" | "eye-height" | "attribute" | "attribute-modifiers" | "attribute-value"
        );
    }
    if contract == "host:loot/tables" {
        return matches!(
            function,
            "vanilla"
                | "roll"
                | "roll-with"
                | "roll-fishing"
                | "test"
                | "modify"
                | "integer"
                | "float"
        );
    }
    matches!(
        contract,
        "host:log/log"
            | "host:worlds/read"
            | "host:clients/read"
            | "host:players/read"
            | "host:players/state"
            | "host:progress/read"
            | "host:settings/read"
            | "host:inventory/read"
            | "host:recipes/read"
            | "host:advancements/read"
            | "host:blocks/read"
            | "host:entities/read"
            | "host:data/read"
            | "host:access/read"
            | "host:permissions/read"
            | "host:placeholders/read"
            | "host:scoreboard/read"
            | "host:rays/query"
            | "host:mobs/ground"
            | REGISTRY
            | CACHE
            | VANILLA_DATA
            | DATA_PACKS
            | SAVED_STRUCTURES
            | OLD_CHUNKS
            | TELEMETRY
            | INSTANCE
            | VIEWS
    )
}
