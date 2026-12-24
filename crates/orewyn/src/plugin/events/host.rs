//! The events of the host, from the sidecar files in `wit/`.

use std::sync::OnceLock;

use super::def::EventDef;
use super::parse::{Sidecar, parse_sidecar};

/// The sidecar files, compiled in. `cargo xtask check` parses each one.
pub const SIDECARS: &[(&str, &str)] = &[
    (
        "wit/orewyn/status/events.toml",
        include_str!("../../../../../wit/orewyn/status/events.toml"),
    ),
    (
        "wit/orewyn/world/events.toml",
        include_str!("../../../../../wit/orewyn/world/events.toml"),
    ),
    (
        "wit/orewyn/block/events.toml",
        include_str!("../../../../../wit/orewyn/block/events.toml"),
    ),
    (
        "wit/orewyn/player/events.toml",
        include_str!("../../../../../wit/orewyn/player/events.toml"),
    ),
    (
        "wit/orewyn/advancement/events.toml",
        include_str!("../../../../../wit/orewyn/advancement/events.toml"),
    ),
    (
        "wit/orewyn/loot/events.toml",
        include_str!("../../../../../wit/orewyn/loot/events.toml"),
    ),
    (
        "wit/orewyn/recipe/events.toml",
        include_str!("../../../../../wit/orewyn/recipe/events.toml"),
    ),
    (
        "wit/test/greeter/events.toml",
        include_str!("../../../../../wit/test/greeter/events.toml"),
    ),
];

fn all() -> &'static Sidecar {
    static ALL: OnceLock<Sidecar> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Sidecar::default();
        for (path, text) in SIDECARS {
            match parse_sidecar(text) {
                Ok(s) => {
                    all.events.extend(s.events);
                    all.read_only.extend(s.read_only);
                }
                // A compiled-in file that does not parse is a bug that a unit test and
                // `cargo xtask check` catch; the host runs on with the events it has.
                Err(e) => tracing_free_error(path, &e),
            }
        }
        all
    })
}

fn tracing_free_error(path: &str, why: &str) {
    // ponytail: `orewyn-plugin` has no logger; the unit test `host_sidecars_parse` fails first.
    let _ = (path, why);
}

/// The events that the host raises, with their fields.
#[must_use]
pub fn host_events() -> &'static [EventDef] {
    &all().events
}

/// The contract functions that a plugin may call while it decides an event,
/// as `(contract, function)`.
#[must_use]
pub fn read_only_calls() -> &'static [(String, String)] {
    &all().read_only
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_sidecars_parse() {
        for (path, text) in SIDECARS {
            let parsed = parse_sidecar(text);
            assert!(parsed.is_ok(), "{path}: {parsed:?}");
        }
        assert!(host_events().iter().any(|e| e.id == "orewyn:status/ping"));
        assert!(
            read_only_calls()
                .iter()
                .any(|(c, f)| c == "test:greeter/api" && f == "greet")
        );
    }
}
