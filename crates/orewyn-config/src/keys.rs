//! The keys of the config for `cargo xtask docs`.

use crate::config::Key;

mod access;
mod backup;
mod database;
mod general;
mod play;
mod plugin;

/// Every key, in file order and in groups, for `cargo xtask docs`.
pub const KEYS: &[&[Key]] = &[
    general::KEYS,
    access::KEYS,
    play::KEYS,
    REST,
    backup::KEYS,
    crate::config::cluster::KEYS,
    crate::config::service::KEYS,
    plugin::KEYS,
    database::KEYS,
    crate::config::join::KEYS,
    crate::config::join::PACK_KEYS,
    crate::config::admin::KEYS,
    crate::config::otlp::KEYS,
    crate::config::management::KEYS,
    crate::config::http::KEYS,
    crate::config::query::KEYS,
    crate::config::log::KEYS,
];

const REST: &[Key] = &[
    Key {
        name: "max-tick-time-ms",
        doc: "Milliseconds one tick may run (vanilla: `max-tick-time`). Past it the instance writes a crash report and the process exits with status 1, so that a service manager restarts it. At least 1000, or 0 for no limit.",
    },
    Key {
        name: "crash-report-dir",
        doc: "Directory for crash reports. A panic writes a report there, with the version, the redacted config, the plugin list and, when recording is on, a redacted copy of the replay.",
    },
    Key {
        name: "commands.disabled",
        doc: "Commands that are turned off, by name, whoever provides them, such as `[\"seed\", \"me\"]`. On a proxy, the commands of the proxy.",
    },
    Key {
        name: "commands.permissions",
        doc: "The operator level, 0 to 4, that the permission of a command needs, in place of its default: `\"orewyn:command.seed\" = 0`, `\"acme:arena/admin\" = 3`. `false` takes the level away, so that only a permission plugin gives it. The rights of operators are `orewyn:selector`, `orewyn:game-master-blocks`, `orewyn:spawn-protection.bypass`, `orewyn:notify.commands` and `orewyn:notify.warnings`. On a proxy, `orewyn:command.instance` and `orewyn:command.proxy-version`.",
    },
    Key {
        name: "forwarding.mode",
        doc: "`\"velocity\"` accepts players only from a Velocity proxy with modern forwarding: the proxy checks them and sends their address, UUID, name and skin, and a login without a valid signed answer is refused. `online-mode` then has no effect, and `max-connections-per-address` is not applied, because every player comes from the proxy's address. `\"none\"` lets players connect directly. Read at start.",
    },
    Key {
        name: "forwarding.secret-file",
        doc: "The file with the secret that the proxy and the instance share (Velocity's `forwarding.secret`); spaces and line ends around it are ignored, and the secret needs at least 12 bytes. The environment variable `OREWYN_FORWARDING_SECRET` wins over the file. Used when `forwarding.mode` is `\"velocity\"`, and on a proxy when an instance of `cluster.external` takes forwarding.",
    },
    Key {
        name: "worlds.default",
        doc: "The world that players join. It can stay empty when one world is configured. With no `[worlds]` table the instance has one world, `orewyn:world`.",
    },
    Key {
        name: "worlds.max",
        doc: "Most worlds at once, persistent and temporary. Each persistent world is a table `[worlds.\"namespace:name\"]`. Its keys: `type` (the dimension type, `minecraft:overworld`, `minecraft:the_nether` or `minecraft:the_end`; worlds with different types may share one `path`), `seed` (an integer, or text that is hashed as vanilla does; empty picks a random seed that storage keeps), `generator`, `storage`, `lighting`, `physics` and `mobs` (`generator`, `physics` and `mobs` are plugin IDs that provide `orewyn:world-gen/api`, `orewyn:physics/api` and `orewyn:mobs/api`; `vanilla:mobs` is built in, and a world with no `mobs` has mobs that stand still; `lighting` is the built-in `vanilla:lighting`; `storage` is a built-in storage, `vanilla:anvil`, `linear:storage`, `slime:storage` or `polar:storage`; empty means a void world, chunks in memory only, full sky light, and moves that are trusted; a config with no world tables gets one world `orewyn:world` with `orewyn:flat` (the flat world of the core; a stored world that was made another way stops the start: name the plugin `fallow:world-gen`), `vanilla:anvil` at `worlds/world`, `vanilla:lighting`, `vanilla:physics` and `vanilla:mobs`, and a table that you write keeps exactly the keys you write), `path` (the storage settings, for example the folder of a `vanilla:anvil` or `linear:storage` world, or the file of a `polar:storage` world) and `spawn = [x, y, z]` (optional: a generator finds the spawn point otherwise; players appear exactly on a point set here, and around any other by the game rule `respawn_radius`), `read-only` (default `false`; `true`: the stored world, which must exist, is read and never written, and changes are lost when the instance stops), `game-mode` (`survival`, `creative`, `adventure` or `spectator`: the mode of players who join for the first time or enter the world; empty keeps the mode, and new players get `gamemode`), `difficulty` (`peaceful`, `easy`, `normal` or `hard`; empty takes the difficulty of the saved world, else `easy`), `hardcore` (default `false`; `true`: the difficulty is locked to `hard` and a player who dies respawns as a spectator; an Anvil world whose `level.dat` is hardcore stays so without the key, and the key writes the flag there unless the world is read-only; worlds that share a `path` are hardcore together), `nether` and `end` (on an overworld only: the world IDs of the Nether and the End that its portals lead to; empty links the worlds with the same `storage` and `path`), `preset` (vanilla's world preset of an overworld, which its generator must have: `normal`, `flat`, `large_biomes`, `amplified` or `single_biome_surface`; a preset other than `normal` that storage holds wins), `biome` (of `orewyn:flat`, `flat` and `single_biome_surface`; default `minecraft:plains`) and a table `flat` with `layers` (from the bottom up, `block` or `count*block`), `features`, `lakes` and `structure-sets` (`orewyn:flat` takes only `layers`). The `minecraft` namespace is reserved.",
    },
    Key {
        name: "worlds.view-distance",
        doc: "Chunks around a player that the client sees and the instance loads, 2 to 32. It is the view distance in the join packet. The management method `serversettings/view_distance/set` changes it until the instance stops.",
    },
    Key {
        name: "worlds.keep-upgrade-backup",
        doc: "An upgrade of a world from an older version keeps the originals of the files it changes in `<world>/upgrade-backup/<DataVersion>/`. `false` removes that folder when `orewyn upgrade` has upgraded the whole world.",
    },
    Key {
        name: "worlds.region-file-compression",
        doc: "How chunks are compressed in region files (vanilla: `region-file-compression`): `\"deflate\"`, `\"lz4\"` (larger files, less processor time) or `\"none\"`. It applies to what is written from now on: each chunk says how it is stored, so a world can hold all three and needs no conversion. The terrain files of `linear:storage` are always zstd; its entity and point of interest files follow this key.",
    },
    Key {
        name: "worlds.allowed-links",
        doc: "Folders that a linked folder inside a world may lead into, such as `[\"/mnt/disk\"]` for a `region/` that you linked to another disk. A world with a link to any other folder outside itself is refused: a world from somewhere else can hold one, and a save would write there. A read-only world is not checked.",
    },
    Key {
        name: "worlds.save-interval",
        doc: "Ticks between saves of changed chunks (vanilla: 6000). Chunks also save at shutdown.",
    },
    Key {
        name: "worlds.unload-delay",
        doc: "Ticks that a chunk with no player near it stays loaded before it saves and unloads.",
    },
    Key {
        name: "worlds.max-chained-neighbor-updates",
        doc: "Most neighbour updates that one change of a block sets off before the rest of the chain is dropped and the log says so (vanilla: `max-chained-neighbor-updates`, 1000000). `0` for no limit: a circuit that feeds itself then holds the tick until `max-tick-time-ms` ends the process.",
    },
    Key {
        name: "worlds.saved-folder",
        doc: "The folder of the saved worlds that plugins with `host:saved-worlds/manage` create, one folder `<namespace>/<name>` each.",
    },
    Key {
        name: "worlds.max-saved",
        doc: "Most saved worlds that the folder holds, loaded or not; a plugin cannot create or copy past it. 0 turns saved worlds off. Loaded ones also count toward `worlds.max`.",
    },
    Key {
        name: "templates.max-chunks",
        doc: "Most stored chunks of one template; a template over the limit stops the start. Each template is a table `[templates.\"namespace:name\"]`. Its keys: `storage` (a built-in storage that can open a world read-only, for example `vanilla:anvil` or `polar:storage`), `path` (the storage settings, for example the folder of an Anvil world or a Polar file) and `preload` (load every chunk at start; default `false`: a chunk loads when a copy first uses it). A template is never written.",
    },
    Key {
        name: "plugins.dir",
        doc: "Directory with the plugin packages (WebAssembly components). Each other key of `[plugins]` is a plugin ID: `\"vendor:name\" = false` turns a plugin and its children off. The parts of vanilla survival that Orewyn holds itself have IDs too, read at start: `vanilla:mobs`, `vanilla:redstone`, `vanilla:growth`, `vanilla:copper`, `vanilla:hunger`, `vanilla:daylight`, `vanilla:sleep`, `vanilla:advancements`, `vanilla:statistics`, `vanilla:recipe-book`, `vanilla:portals`, `vanilla:loot`, `vanilla:fishing`, `vanilla:hives`, `vanilla:commands` and `vanilla:trading` ([what each stops](../guides/plugins.md#turn-off-parts-of-vanilla-survival)), and `[plugins.\"vendor:name\"]` with `enabled` and `permissions.approved = [...]` also approves its permissions. In the same table, `permissions.hosts` and `permissions.private-hosts` list where a plugin with `host:http/send` may send requests (`host` or `host:port`; only the second reaches private addresses). `raise-limits = true` in that table gives the plugin the higher `[limits]` (hard deadline, memory) that its manifest asks for; it is off by default and `approve-all-permissions` does not turn it on. A plugin runs once on an instance. It gets the events, rows and calls of every world. A plugin's own settings and files are in its folder, `<plugins.dir>/<namespace>.<name>/`: `config.toml`, `config.json`, `config.yml` or `config.yaml` holds the values that it reads with `host:settings/read`; a change reaches the plugin within seconds, with no restart.",
    },
    Key {
        name: "plugins.threads",
        doc: "Threads that run the plugins, beside the thread of the ticks and at a lower priority than it. 0 is as many as there are cores. One plugin handles one call at a time; plugins that reach each other through contracts share their turn. It is also how many plugins start at the same time. Read at start. 0 to 256.",
    },
    Key {
        name: "plugins.cache-dir",
        doc: "Directory for the precompiled plugin cache. The host compiles each package once and keeps the machine code here; a start or a reload of an unchanged package reads it. The directory holds native code: only the instance's user may write to it. Empty turns the cache off. A cache that cannot be written, or whose directory its group or everyone can write to, is skipped with a warning.",
    },
    Key {
        name: "plugins.approve-all-permissions",
        doc: "Approve every permission that a plugin asks for, so plugins start without a `permissions.approved` list. Off by default: a plugin stays off until the config approves its permissions, and a start prints the lines that do so. Turn it on only for your own local test builds; the server logs a warning at start.",
    },
    Key {
        name: "events.max-child-depth",
        doc: "Deepest chain of child events, and most generations of events raised in React for one tick. A child over the depth is cancelled and logged with the chain of its parents; events raised in React after the last generation wait for the next tick.",
    },
    Key {
        name: "events.rank",
        doc: "Plugin IDs that break ties inside one band, first wins. Two plugins of one band that set or override the same event field and are not all in the list stop the start with a conflict report. A plugin moves to another band with `band = \"admin\"`, `\"protection\"`, `\"gameplay\"` or `\"cosmetic\"` in its `[plugins.\"vendor:name\"]` table.",
    },
    Key {
        name: "events.inspector.enabled",
        doc: "Write each state change and decision of each event to the inspector file.",
    },
    Key {
        name: "events.inspector.path",
        doc: "The inspector file, as JSON lines with a `v` field (version 1). See `docs/reference/events.md`.",
    },
    Key {
        name: "events.inspector.max-mib",
        doc: "The inspector file stops growing at this size, in MiB.",
    },
    Key {
        name: "replay.record",
        doc: "Record the inputs and the output digest of every tick for a deterministic replay. Off by default. Replay a file with `cargo xtask replay <file>`.",
    },
    Key {
        name: "replay.path",
        doc: "The recording. `--record <file>` on the command line sets it and turns recording on.",
    },
    Key {
        name: "replay.full-outputs",
        doc: "Keep what each tick answered as text, not only its digest, so that a replay can show how a differing tick differs. Files get larger.",
    },
    Key {
        name: "regions.simulation-distance-chunks",
        doc: "Chunks around a player that tick, vanilla's `simulation-distance`; the sections of a player's square are its footprint, which is active. The management method `serversettings/simulation_distance/set` changes it until the instance stops.",
    },
    Key {
        name: "tick.workers",
        doc: "Threads that tick regions and plugins on a work-stealing pool. 0 is the number of cores. 1 runs every phase on the tick thread with no pool. The result of a tick does not depend on this number.",
    },
    Key {
        name: "tick.generation-threads",
        doc: "Threads that generate and light chunks beside the ticks, at most 256. 0 is as many as `tick.workers`. No tick waits for them, and on Linux they run at a lower priority than the ticks. While ticks are late, fewer steps run at once, down to half of these threads. Set fewer when the instance shares the machine, or when its container has a CPU quota. The chunks do not depend on this number.",
    },
    Key {
        name: "tick.random-tick-speed",
        doc: "Random ticks in each chunk section in each tick, within the simulation distance This starts the game rule `random_tick_speed` of a world with no saved rules; a save or `/gamerule` wins. 0 turns random ticks off; at most 4096.",
    },
];
