//! The behaviours that ship in `behaviours/`, built into the library so that
//! tests need no path.

use std::collections::BTreeMap;

use super::behaviour::Behaviour;

const FILES: [&str; 4] = [
    include_str!("behaviours/idle.toml"),
    include_str!("behaviours/churn.toml"),
    include_str!("behaviours/walker.toml"),
    include_str!("behaviours/chatty-packets.toml"),
];

/// The built-in behaviours by ID.
#[must_use]
pub fn behaviours() -> BTreeMap<String, Behaviour> {
    FILES
        .iter()
        .filter_map(|text| Behaviour::parse(text).ok())
        .map(|b| (b.id.clone(), b))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_builtin_file_parses() {
        assert_eq!(super::behaviours().len(), super::FILES.len());
    }
}
