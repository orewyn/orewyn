//! The events of the host, from the sidecar files in `wit/`.

use std::sync::OnceLock;

use super::def::EventDef;
use super::parse::{Sidecar, parse_sidecar};

/// Every `events.toml` under `wit/`, as `(path, text)`, listed when the crate is built.
pub const SIDECARS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/sidecars.rs"));

fn all() -> &'static Sidecar {
    static ALL: OnceLock<Sidecar> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Sidecar::default();
        // A compiled-in file that does not parse is a bug that a unit test and
        // `cargo xtask check` catch; the host runs on with the events it has.
        for s in SIDECARS
            .iter()
            .filter_map(|(_, text)| parse_sidecar(text).ok())
        {
            all.events.extend(s.events);
            all.read_only.extend(s.read_only);
        }
        all
    })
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
