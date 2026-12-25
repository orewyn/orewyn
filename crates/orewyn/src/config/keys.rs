//! The keys of the config for `cargo xtask docs`.

use crate::config::Key;

mod access;
mod database;
mod play;
mod plugin;
mod saved;

/// Every key, in file order and in groups, for `cargo xtask docs`.
pub const KEYS: &[&[Key]] = &[
    GENERAL,
    access::KEYS,
    play::KEYS,
    REST,
    saved::KEYS,
    crate::config::cluster::KEYS,
    crate::config::service::KEYS,
    plugin::KEYS,
    database::KEYS,
    crate::config::join::KEYS,
    crate::config::join::PACK_KEYS,
    crate::config::admin::KEYS,
    crate::config::management::KEYS,
    crate::config::http::KEYS,
    crate::config::query::KEYS,
    crate::config::log::KEYS,
];

const GENERAL: &[Key] = &[
    Key {
        name: "config-version",
        doc: "The version of the config schema that the file is written for. A file without it is version 0 and is upgraded while it is read; the file itself is not changed. A newer version than the build reads is refused.",
    },
    Key {
        name: "mode",
        doc: "What this instance is: `standalone` (players join it), `proxy` (holds the players of a cluster), `game` (runs worlds and plugins behind a proxy) or `service` (keeps the data that a cluster shares). `bind` and `port`, where players connect, are used by `standalone` and `proxy`.",
    },
    Key {
        name: "bind",
        doc: "IP address to listen on.",
    },
    Key {
        name: "port",
        doc: "TCP port.",
    },
    Key {
        name: "motd",
        doc: "Message of the day in the server list. The management method `serversettings/motd/set` changes it until the instance stops.",
    },
    Key {
        name: "favicon",
        doc: "Path to a 64x64 PNG for the server list. Empty for none.",
    },
    Key {
        name: "max-players",
        doc: "Most players at once, shown in the server list. An operator with `bypassesPlayerLimit` joins past it. The management method `serversettings/max_players/set` changes it until the instance stops.",
    },
    Key {
        name: "online-mode",
        doc: "Check players with the Mojang session server. `false` is for development only.",
    },
    Key {
        name: "compression-threshold",
        doc: "Compress packets of at least this many bytes. `-1` turns compression off.",
    },
    Key {
        name: "allow-transfers",
        doc: "Accept clients that arrive by a transfer from another server. The management method `serversettings/accept_transfers/set` changes it until the instance stops.",
    },
    Key {
        name: "max-connections",
        doc: "Most open connections in total.",
    },
    Key {
        name: "max-connections-per-address",
        doc: "Most open connections from one IP address.",
    },
    Key {
        name: "proxy-protocol-trusted",
        doc: "Addresses and networks of the TCP load balancers in front of the game port, such as `[\"10.0.0.5\", \"10.1.0.0/16\"]`. When it is not empty, every connection must come from one of them and start with a PROXY protocol header, version 1 or 2, and the address in the header is the player's address for limits, bans and plugins; any other connection is closed. Empty, the default, is off. Only list addresses that nobody else can send from. Read at start.",
    },
    Key {
        name: "keep-alive-interval-ms",
        doc: "Milliseconds between keep-alives (vanilla: 15000).",
    },
    Key {
        name: "keep-alive-timeout-ms",
        doc: "Milliseconds a client has to answer a keep-alive.",
    },
    Key {
        name: "login-timeout-ms",
        doc: "Milliseconds a client has for each step before play.",
    },
    Key {
        name: "pre-play-timeout-ms",
        doc: "Milliseconds a client has in total to reach play after it connects. A client that takes longer is disconnected.",
    },
    Key {
        name: "max-logins-per-address-per-minute",
        doc: "Logins a minute that one address may start; an IPv6 `/64` counts as one address. A minute of logins may come at once. A login over the limit is refused with a reason before the key exchange and the session check. Server list pings do not count.",
    },
    Key {
        name: "max-packets-per-second",
        doc: "Packets a second that a client in play may send on average. A burst of up to 7 seconds of packets passes; a client that sends more is disconnected with `disconnect.spam`.",
    },
    Key {
        name: "services-discovery-url",
        doc: "URL of the Minecraft services discovery document, which names the session check endpoint. It must be `https`; `http` is accepted only for a loopback address, for tests.",
    },
    Key {
        name: "session-timeout-ms",
        doc: "Milliseconds each request to the session service may take.",
    },
    Key {
        name: "data-dir",
        doc: "Directory created by `cargo xtask extract-data`.",
    },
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
        doc: "Built-in commands that are turned off, by name, such as `[\"seed\", \"me\"]`.",
    },
    Key {
        name: "commands.permissions",
        doc: "The operator level, 0 to 4, that a named permission of a plugin needs, in place of the plugin's default: `\"acme:arena/admin\" = 3`.",
    },
    Key {
        name: "forwarding.mode",
        doc: "`\"velocity\"` accepts players only from a Velocity proxy with modern forwarding: the proxy checks them and sends their address, UUID, name and skin, and a login without a valid signed answer is refused. `online-mode` then has no effect, and `max-connections-per-address` is not applied, because every player comes from the proxy's address. `\"none\"` lets players connect directly. Read at start.",
    },
    Key {
        name: "forwarding.secret-file",
        doc: "The file with the secret that the proxy and the instance share (Velocity's `forwarding.secret`); spaces and line ends around it are ignored. The environment variable `OREWYN_FORWARDING_SECRET` wins over the file. Used only when `forwarding.mode` is `\"velocity\"`.",
    },
    Key {
        name: "worlds.default",
        doc: "The world that players join. It can stay empty when one world is configured. With no `[worlds]` table the instance has one world, `orewyn:world`.",
    },
    Key {
        name: "worlds.max",
        doc: "Most worlds at once, persistent and temporary. Each persistent world is a table `[worlds.\"namespace:name\"]`. Its keys: `type` (the dimension type, `minecraft:overworld`, `minecraft:the_nether` or `minecraft:the_end`; worlds with different types may share one `path`), `seed` (an integer, or text that is hashed as vanilla does; empty picks a random seed that storage keeps), `generator`, `storage`, `lighting` and `physics` (plugin IDs that provide `orewyn:world-gen/api`, `orewyn:world-storage/api`, `orewyn:lighting/api` and `orewyn:physics/api`; empty means a void world, chunks in memory only, full sky light, and moves that are trusted; a config with no world tables gets one world `orewyn:world` with `vanilla:overworld`, `vanilla:anvil` at `worlds/world`, `vanilla:lighting` and `vanilla:physics`, and a table that you write keeps exactly the keys you write), `path` (the storage settings, for example the folder of a `vanilla:anvil` or `linear:storage` world, or the file of a `polar:storage` world) and `spawn = [x, y, z]` (optional: a generator finds the spawn point otherwise; players appear exactly on a point set here, and around any other by the game rule `respawn_radius`), `read-only` (default `false`; `true`: the stored world, which must exist, is read and never written, and changes are lost when the instance stops), `game-mode` (`survival`, `creative`, `adventure` or `spectator`: the mode of players who join for the first time or enter the world; empty keeps the mode, and new players get `gamemode`), `difficulty` (`peaceful`, `easy`, `normal` or `hard`; empty takes the difficulty of the saved world, else `easy`), `hardcore` (default `false`; `true`: the difficulty is locked to `hard` and a player who dies respawns as a spectator; an Anvil world whose `level.dat` is hardcore stays so without the key, and the key writes the flag there unless the world is read-only; worlds that share a `path` are hardcore together), `nether` and `end` (on an overworld only: the world IDs of the Nether and the End that its portals lead to; empty links the worlds with the same `storage` and `path`), `preset` (with `vanilla:overworld` only: vanilla's world preset, `normal`, `flat`, `large_biomes`, `amplified` or `single_biome_surface`; a preset other than `normal` that storage holds wins), `biome` (of `flat` and `single_biome_surface`; default `minecraft:plains`) and a table `flat` with `layers` (from the bottom up, `block` or `count*block`), `features`, `lakes` and `structure-sets`. The `minecraft` namespace is reserved.",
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
        name: "worlds.save-interval",
        doc: "Ticks between saves of changed chunks (vanilla: 6000). Chunks also save at shutdown.",
    },
    Key {
        name: "worlds.job-share",
        doc: "The share of each tick, in percent, that generation and lighting jobs may use on each worker.",
    },
    Key {
        name: "worlds.unload-delay",
        doc: "Ticks that a chunk with no player near it stays loaded before it saves and unloads.",
    },
    Key {
        name: "templates.max-chunks",
        doc: "Most stored chunks of one template; a template over the limit stops the start. Each template is a table `[templates.\"namespace:name\"]`. Its keys: `storage` (a plugin ID that provides `orewyn:world-storage/api` and can open a world read-only, for example `vanilla:anvil` or `polar:storage`), `path` (the storage settings, for example the folder of an Anvil world or a Polar file) and `preload` (load every chunk at start; default `false`: a chunk loads when a copy first uses it). A template is never written.",
    },
    Key {
        name: "plugins.dir",
        doc: "Directory with the plugin packages (WebAssembly components). Each other key of `[plugins]` is a plugin ID: `\"vendor:name\" = false` turns a plugin and its children off (`\"vanilla:worldgen\" = false` turns off the vanilla world generators), and `[plugins.\"vendor:name\"]` with `enabled` and `permissions.approved = [...]` also approves its permissions. In the same table, `permissions.hosts` and `permissions.private-hosts` list where a plugin with `host:http/send` may send requests (`host` or `host:port`; only the second reaches private addresses). `raise-limits = true` in that table gives the plugin the higher `[limits]` (hard deadline, memory) that its manifest asks for; it is off by default and `approve-all-permissions` does not turn it on. The same table sets `scope = \"world\"` (one copy in each world where the plugin is enabled; the manifest must declare it in `scaling.safe`) and `worlds = [\"orewyn:arena\", \"acme:match-*\"]` (the worlds where it runs; an entry can end with `*`). A foundation with no `worlds` runs in all worlds, an extension with none in the default world only. A plugin's own settings and files are in its folder, `<plugins.dir>/<namespace>.<name>/`: `config.toml` holds the values that it reads with `host:settings/read`; a change reaches the plugin within seconds, with no restart.",
    },
    Key {
        name: "plugins.cache-dir",
        doc: "Directory for the precompiled plugin cache. The host compiles each package once and keeps the machine code here; a start or a reload of an unchanged package reads it. The directory holds native code: only the instance's user may write to it. Empty turns the cache off. A cache that cannot be written is skipped with a warning.",
    },
    Key {
        name: "plugins.approve-all-permissions",
        doc: "Approve every permission that a plugin asks for, so plugins start without a `permissions.approved` list. On by default to keep local testing easy; the server logs a warning at start. Set it to false on a server with plugins you do not trust: then each plugin stays off until the config approves its permissions one by one.",
    },
    Key {
        name: "plugins.preset",
        doc: "A preset of scopes. `performance` puts every enabled first-party plugin (foundation) that declares `region` in `[scaling] safe` at region scope. A `scope` that you set for a plugin wins over the preset.",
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
        name: "regions.merge-buffer-sections",
        doc: "Sections (128 blocks) under which two regions merge, and at or over which a gap can split a region. At least 1. Merges happen at the start of a tick, before any region ticks.",
    },
    Key {
        name: "regions.split-delay-ticks",
        doc: "Ticks that a gap inside a region must last before the region splits (600 is 30 seconds). A gap that closes first resets the timer.",
    },
    Key {
        name: "regions.simulation-distance-chunks",
        doc: "Chunks around a player that tick, vanilla's `simulation-distance`; the sections of a player's square are its footprint, which regions are made of. The management method `serversettings/simulation_distance/set` changes it until the instance stops.",
    },
    Key {
        name: "tick.workers",
        doc: "Threads that tick regions and plugin copies on a work-stealing pool. 0 is the number of cores. 1 runs every phase on the tick thread with no pool. The result of a tick does not depend on this number.",
    },
    Key {
        name: "tick.max-call-rounds",
        doc: "Most rounds of queued contract calls from region copies in one tick. Calls over the limit return an error and the log names the plugins.",
    },
    Key {
        name: "tick.random-tick-speed",
        doc: "Random ticks in each chunk section in each tick, within the simulation distance This starts the game rule `random_tick_speed` of a world with no saved rules; a save or `/gamerule` wins. 0 turns random ticks off; at most 4096.",
    },
];
