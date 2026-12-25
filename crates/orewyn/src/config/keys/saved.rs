//! The keys of the saved worlds.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "worlds.saved-folder",
        doc: "The folder of the saved worlds that plugins with `host:saved-worlds/manage` create, one folder `<namespace>/<name>` each.",
    },
    Key {
        name: "worlds.max-saved",
        doc: "Most saved worlds that the folder holds, loaded or not; a plugin cannot create or copy past it. 0 turns saved worlds off. Loaded ones also count toward `worlds.max`.",
    },
];
