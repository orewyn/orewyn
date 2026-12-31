//! The switches of parts that left the instance for a plugin. A config that still names one is
//! told which plugin to install.

use super::value;
use crate::ConfigError;

/// Each switch, and what to say to a config that has it.
const SWITCHES: &[(&str, &str, &str)] = &[
    (
        "vanilla:crafting",
        "plugins.\"vanilla:crafting\"",
        "Orewyn holds no crafting stations or vanilla recipes: install the plugin \
         `fallow:crafting` for them, and delete this key",
    ),
    (
        "vanilla:fire",
        "plugins.\"vanilla:fire\"",
        "Orewyn neither spreads fire nor lets lava light it: install the plugin `fallow:fire` \
         for them, and delete this key",
    ),
];

/// Refuses a config whose `[plugins]` names a switch that is gone.
pub(super) fn refuse(names: impl Fn(&str) -> bool) -> Result<(), ConfigError> {
    let found = SWITCHES.iter().find(|(id, ..)| names(id));
    found.map_or(Ok(()), |&(_, key, why)| Err(value(key, why)))
}
