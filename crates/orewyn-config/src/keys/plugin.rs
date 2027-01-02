//! The keys of `[plugin-reload]` and `[plugin-limits]`.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "plugin-reload.enabled",
        doc: "Look for changed, added and removed plugin files, and for changed toggles and permissions in the config file, while the instance runs, and apply them between two ticks. A changed setting or log level in the config file applies too. `false` loads plugins at start only and reads the config file at start only.",
    },
    Key {
        name: "plugin-reload.poll-ms",
        doc: "Milliseconds between two looks at the plugin directory and the config file.",
    },
    Key {
        name: "plugin-reload.debounce-ms",
        doc: "Changes that are seen within this many milliseconds of each other make one reload.",
    },
    Key {
        name: "plugin-reload.budget-ms",
        doc: "Milliseconds that the save, migrate and restore steps of one reload may take together. A reload over the budget is rolled back. Must be under 50, one tick.",
    },
    Key {
        name: "plugin-reload.save-interval-ticks",
        doc: "Ticks between two saves of each plugin that has a save hook. After a trap the new copy restores the last good save. At least 1.",
    },
    Key {
        name: "plugin-reload.state-max-mib",
        doc: "Most MiB that the save hook of one plugin may return. A plugin over the limit keeps its previous save, and a reload that needs it is rolled back.",
    },
    Key {
        name: "plugin-limits.soft-deadline-ms",
        doc: "A plugin call over this many milliseconds logs an overrun and continues.",
    },
    Key {
        name: "plugin-limits.hard-deadline-ms",
        doc: "The most milliseconds that a tick waits for a call that it needs at once: a decision, the apply hook of a plugin's own event, a command inside a command, a use of a claimed block and a station question. The time that the call waits for its turn counts. A call that is late counts as timed out, and so does each further one to that plugin until its handler has ended. The handler is not stopped. Must be under 25, half a tick. A plugin whose manifest asks for more gets it only with `raise-limits = true` in its `[plugins.\"<id>\"]` table.",
    },
    Key {
        name: "plugin-limits.hang-deadline-ms",
        doc: "A plugin call that runs for more than this many milliseconds traps: it guards against a plugin that hangs. At least the hard deadline and at most 60000.",
    },
    Key {
        name: "plugin-limits.memory-mib",
        doc: "Memory for each plugin copy, in MiB, over all its linear memories. A copy that grows past it traps, and so does a call that would make the host copy more than it. A plugin whose manifest asks for more gets it only with `raise-limits = true`.",
    },
    Key {
        name: "plugin-limits.shared-cache-mib",
        doc: "Most memory, in MiB, that the values of `host:cache/shared` of one plugin take: what the copies of a generator plugin share, so that they compute it once. The value used longest ago goes first, and a reload empties it. 0 keeps none. The chunks do not depend on this number. 0 to 4096.",
    },
    Key {
        name: "plugin-limits.view-memory-mib",
        doc: "Most MiB of chunks that a view which a plugin keeps (`host:views`) may alone hold. A plugin over it is moved to the newest view and told. 1 to 4096.",
    },
    Key {
        name: "plugin-limits.view-distance",
        doc: "Most chunks of view distance that a plugin can give one player (`host:clients`): 2 to 32. A longer ask is cut to it. A view distance of `n` loads (2n+1)² chunks for a player, so raise it only for a plugin that needs it. It does not limit `worlds.view-distance`.",
    },
    Key {
        name: "plugin-limits.job-deadline-ms",
        doc: "A job that a plugin started (`host:jobs`) and that runs for more than this many milliseconds is stopped. It is also the deadline of a call to `generate` of a generator plugin, which no tick waits for. 1 to 60000.",
    },
    Key {
        name: "plugin-limits.traps-before-pause",
        doc: "Traps within a minute that pause a plugin that no world uses: 1 second at first, double for each further trap, up to 30 seconds. It loses nothing that it made.",
    },
    Key {
        name: "plugin-limits.entities",
        doc: "Most entities that one plugin has, over all worlds, the mobs of its spawn rules included: 1 to 1000000. A spawn over it is refused, and a spawn rule spawns no more. Raise it for a plugin that runs the mobs of a busy world, as each entity costs tick time and memory.",
    },
];
