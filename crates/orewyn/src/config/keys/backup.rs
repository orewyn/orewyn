//! The keys of the `[backup]` table.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "backup.folder",
        doc: "The folder that `/backup` and the schedule write backups into. It may not be inside the `path` of a world, or hold one.",
    },
    Key {
        name: "backup.interval",
        doc: "Ticks between two scheduled backups of the saved worlds (72000 is an hour). 0 makes none.",
    },
    Key {
        name: "backup.keep",
        doc: "The most backups that are kept, at least 1. The oldest are removed after a new one is made.",
    },
];
