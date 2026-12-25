//! The keys of the `[backup]` table.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "backup.folder",
        doc: "The folder that `/backup` and the schedule write backups into. It may not be inside the `path` of a world or `worlds.saved-folder`, or hold one.",
    },
    Key {
        name: "backup.interval",
        doc: "Ticks between two scheduled backups of the worlds, the saved worlds of plugins and a SQLite database (72000 is an hour). On a service instance, of its storage, with a tick counted as 50 ms. 0 makes none.",
    },
    Key {
        name: "backup.keep",
        doc: "The most backups that are kept, at least 1. The oldest are removed after a new one is made.",
    },
];
