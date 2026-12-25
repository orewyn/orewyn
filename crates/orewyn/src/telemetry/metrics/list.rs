//! The list itself, by name.

use super::Instrument::{Counter, Gauge, Histogram, UpDownCounter};
use super::{Metric, metric};

/// Dense around the 50 ms that a tick has.
const TICK_BOUNDS: &[f64] = &[
    0.001, 0.0025, 0.005, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.075, 0.1, 0.25, 0.5, 1.0,
];
/// The bounds that the HTTP conventions ask for.
const HTTP_BOUNDS: &[f64] = &[
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];
/// The bounds that the database conventions ask for.
const DB_BOUNDS: &[f64] = &[
    0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

/// Links to the other instances of a cluster.
pub const CLUSTER_LINKS: Metric = metric(
    "cluster.link.count",
    UpDownCounter,
    "{link}",
    "Other instances that are linked now: game instances on a proxy or a service instance, the service instance on a game instance.",
);
/// Requests of plugins to their database.
pub const DB_DURATION: Metric = metric(
    "db.client.operation.duration",
    Histogram,
    "s",
    "Time of each database request of a plugin, with the wait for a connection.",
)
.by(&["db.operation.name", "db.system.name", "error.type"])
.within(DB_BOUNDS);
/// Requests to the session service.
pub const HTTP_CLIENT_DURATION: Metric = metric(
    "http.client.request.duration",
    Histogram,
    "s",
    "Time of each request to the Minecraft session service.",
)
.by(&[
    "error.type",
    "http.request.method",
    "http.response.status_code",
    "server.address",
    "server.port",
])
.within(HTTP_BOUNDS);
/// Requests to the HTTP listener of the plugins.
pub const HTTP_SERVER_DURATION: Metric = metric(
    "http.server.request.duration",
    Histogram,
    "s",
    "Time of each request to the HTTP listener of the plugins.",
)
.by(&[
    "error.type",
    "http.request.method",
    "http.response.status_code",
    "url.scheme",
])
.within(HTTP_BOUNDS);
/// Entities in the store.
pub const ENTITIES: Metric = metric(
    "minecraft.entity.count",
    UpDownCounter,
    "{entity}",
    "Entities in memory, players among them.",
);
/// Bytes on the game port.
pub const NETWORK_IO: Metric = metric(
    "minecraft.network.io",
    Counter,
    "By",
    "Bytes on the connections of clients, as they are on the wire.",
)
.by(&["network.io.direction"]);
/// Packets on the game port.
pub const NETWORK_PACKETS: Metric = metric(
    "minecraft.network.packets",
    Counter,
    "{packet}",
    "Packets on the connections of clients.",
)
.by(&["network.io.direction"]);
/// Saves that failed.
pub const SAVE_FAILURES: Metric = metric(
    "minecraft.save.failures",
    Counter,
    "{failure}",
    "Saves of chunks, players, times and world borders that failed.",
);
/// Heap allocations.
pub const ALLOCATIONS: Metric = metric(
    "minecraft.server.allocations",
    Counter,
    "{allocation}",
    "Heap allocations. Only in a build with the cargo feature `metrics`.",
);
/// Allocated bytes.
pub const ALLOCATED: Metric = metric(
    "minecraft.server.allocation.size",
    Counter,
    "By",
    "Heap bytes that were allocated, freed or not. Only in a build with the cargo feature `metrics`.",
);
/// Free space for the worlds.
pub const STORAGE_AVAILABLE: Metric = metric(
    "minecraft.storage.available",
    Gauge,
    "By",
    "Usable space on the fullest disk of the worlds that are saved. Absent while it is not known.",
);
/// Tick durations.
pub const TICK_DURATION: Metric = metric(
    "minecraft.tick.duration",
    Histogram,
    "s",
    "Time the kernel thread spent on each tick. A tick has 0.05 s.",
)
.within(TICK_BOUNDS);
/// Chunks in memory.
pub const CHUNKS: Metric = metric(
    "minecraft.world.chunk.count",
    UpDownCounter,
    "{chunk}",
    "Chunks in memory, over all worlds.",
);
/// Players online.
pub const PLAYERS: Metric = metric(
    "player.count",
    UpDownCounter,
    "{player}",
    "Players online: in the worlds of this instance, or connected to this proxy.",
);
/// Logins.
pub const LOGIN_DURATION: Metric = metric(
    "player.login.duration",
    Histogram,
    "s",
    "Time from the handshake to the end of the login, with the session check.",
)
.by(&["error.type"])
.within(HTTP_BOUNDS);
/// Time in plugin calls.
pub const PLUGIN_TIME: Metric = metric(
    "plugin.call.time",
    Counter,
    "s",
    "Time in the tick calls of each plugin, over all its copies. Calls that a plugin makes into another count for the caller.",
)
.by(&["plugin.id"]);
/// Plugin calls.
pub const PLUGIN_CALLS: Metric = metric(
    "plugin.calls",
    Counter,
    "{call}",
    "Tick calls of each plugin, over all its copies.",
)
.by(&["plugin.id"]);
/// Plugins, running and turned off.
pub const PLUGINS: Metric = metric(
    "plugin.count",
    UpDownCounter,
    "{plugin}",
    "Plugins, by whether they run or were turned off while running, for example after repeated traps.",
)
.by(&["plugin.state"]);
/// Processor time.
pub const CPU_TIME: Metric = metric(
    "process.cpu.time",
    Counter,
    "s",
    "Processor time of the process. Linux only.",
)
.by(&["cpu.mode"]);
/// Resident memory.
pub const MEMORY: Metric = metric(
    "process.memory.usage",
    UpDownCounter,
    "By",
    "Physical memory in use by the process. Linux only.",
);

/// Every metric, by name.
pub const ALL: &[Metric] = &[
    CLUSTER_LINKS,
    DB_DURATION,
    HTTP_CLIENT_DURATION,
    HTTP_SERVER_DURATION,
    ENTITIES,
    NETWORK_IO,
    NETWORK_PACKETS,
    SAVE_FAILURES,
    ALLOCATED,
    ALLOCATIONS,
    STORAGE_AVAILABLE,
    TICK_DURATION,
    CHUNKS,
    PLAYERS,
    LOGIN_DURATION,
    PLUGIN_TIME,
    PLUGIN_CALLS,
    PLUGINS,
    CPU_TIME,
    MEMORY,
];
