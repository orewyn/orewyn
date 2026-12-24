//! The behaviours that ship in `bench/behaviours/`, built into the binary so
//! that tests and the swarm API need no path.

use std::collections::BTreeMap;

use crate::tools::bench::behaviour::Behaviour;

const FILES: [&str; 12] = [
    include_str!("../../../../../bench/behaviours/idle.toml"),
    include_str!("../../../../../bench/behaviours/churn.toml"),
    include_str!("../../../../../bench/behaviours/pinger.toml"),
    include_str!("../../../../../bench/behaviours/walker.toml"),
    include_str!("../../../../../bench/behaviours/chatty-packets.toml"),
    include_str!("../../../../../bench/behaviours/spread-walker.toml"),
    include_str!("../../../../../bench/behaviours/spread-idle.toml"),
    include_str!("../../../../../bench/behaviours/drifter.toml"),
    include_str!("../../../../../bench/behaviours/flyer.toml"),
    include_str!("../../../../../bench/behaviours/stroller.toml"),
    include_str!("../../../../../bench/behaviours/talker.toml"),
    include_str!("../../../../../bench/behaviours/inventory-clicks.toml"),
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
