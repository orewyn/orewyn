//! The keys of `[plugin-reload]` and `[plugin-limits]`.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "plugin-reload.enabled",
        doc: "Look for changed, added and removed plugin files, and for changed toggles, permissions and scopes in the config file, while the instance runs, and apply them between two ticks. `false` loads plugins at start only.",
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
        doc: "Ticks between two saves of each plugin copy that has a save hook. After a trap the new copy restores the last good save. At least 1.",
    },
    Key {
        name: "plugin-reload.state-max-mib",
        doc: "Most MiB that the save hook of one plugin copy may return. A copy over the limit keeps its previous save, and a reload that needs it is rolled back.",
    },
    Key {
        name: "plugin-limits.soft-deadline-ms",
        doc: "A plugin call over this many milliseconds logs an overrun and continues.",
    },
    Key {
        name: "plugin-limits.hard-deadline-ms",
        doc: "A plugin call over this many milliseconds traps. Must be under 25, half a tick. A plugin whose manifest asks for more gets it only with `raise-limits = true` in its `[plugins.\"<id>\"]` table.",
    },
    Key {
        name: "plugin-limits.memory-mib",
        doc: "Memory for each plugin copy, in MiB. A plugin that grows past it traps. A plugin whose manifest asks for more gets it only with `raise-limits = true`.",
    },
    Key {
        name: "plugin-limits.job-deadline-ms",
        doc: "A job that a plugin started (`host:jobs`) and that runs for more than this many milliseconds is stopped. It is also the deadline of a call to `generate` of a generator plugin, which no tick waits for. 1 to 60000.",
    },
    Key {
        name: "plugin-limits.traps-before-disable",
        doc: "Traps before the host disables the plugin and the plugins that need it.",
    },
    Key {
        name: "plugin-limits.max-copies",
        doc: "Most plugin copies in the instance, over all worlds. A world that loads over the limit starts without the copies that do not fit.",
    },
    Key {
        name: "plugin-limits.bus-payload-bytes",
        doc: "Largest payload of one message on the message bus, in bytes.",
    },
    Key {
        name: "plugin-limits.bus-messages-per-tick",
        doc: "Most bus messages that one plugin copy sends in one tick.",
    },
    Key {
        name: "plugin-limits.entities",
        doc: "Most entities that one plugin has, over all worlds, the mobs of its spawn rules included: 1 to 1000000. A spawn over it is refused, and a spawn rule spawns no more. Raise it for a plugin that runs the mobs of a busy world, as each entity costs tick time and memory.",
    },
];
