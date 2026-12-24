//! The keys of `[database]`.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "database.url",
        doc: "The database that plugins share: `sqlite:<file>`, `mysql://…`, `mariadb://…` or `postgres://…`. It is opened when a plugin first uses it. Instances of one cluster use one URL; SQLite can be shared on one machine only.",
    },
    Key {
        name: "database.url-env",
        doc: "An environment variable that holds the URL, so the config file holds no password. Empty uses `database.url`.",
    },
    Key {
        name: "database.max-connections",
        doc: "Most connections for each schema.",
    },
    Key {
        name: "database.timeout-ms",
        doc: "Milliseconds one request may take; migrations may take ten times as long.",
    },
];
