//! The switches of parts that left the instance for a plugin. A config that still names one is
//! told which plugin to install.

use super::value;
use crate::ConfigError;

/// Each switch, and what to say to a config that has it.
const SWITCHES: &[(&str, &str, &str)] = &[
    (
        "vanilla:growth",
        "plugins.\"vanilla:growth\"",
        "Orewyn grows and decays nothing: install the plugin `fallow:growth` for that, and delete this key",
    ),
    (
        "vanilla:copper",
        "plugins.\"vanilla:copper\"",
        "Orewyn ages no copper: install the plugin `fallow:copper` for that, and delete this key",
    ),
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
    (
        "vanilla:hunger",
        "plugins.\"vanilla:hunger\"",
        "Orewyn runs no hunger: install the plugin `fallow:hunger` for it, and delete this key",
    ),
    (
        "vanilla:daylight",
        "plugins.\"vanilla:daylight\"",
        "Orewyn runs no day cycle and changes no weather by itself: install the plugin `fallow:daylight` for them, with `run = true` in its config, and delete this key",
    ),
    (
        "vanilla:sleep",
        "plugins.\"vanilla:sleep\"",
        "Orewyn lets nobody sleep in a bed by itself: install the plugin `fallow:daylight` for it, with `sleep = true` in its config, and delete this key",
    ),
    (
        "vanilla:advancements",
        "plugins.\"vanilla:advancements\"",
        "Orewyn holds no vanilla advancements: install the plugin `fallow:advancements` for them, and delete this key",
    ),
    (
        "vanilla:statistics",
        "plugins.\"vanilla:statistics\"",
        "Orewyn counts no vanilla statistics: install the plugin `fallow:statistics` for them, and delete this key",
    ),
    (
        "vanilla:recipe-book",
        "plugins.\"vanilla:recipe-book\"",
        "Orewyn unlocks no vanilla recipes by itself: install the plugin `fallow:recipe-book` for that, and delete this key",
    ),
    (
        "vanilla:portals",
        "plugins.\"vanilla:portals\"",
        "Orewyn neither lights nor links portals: install the plugin `fallow:portals` for them, and delete this key",
    ),
    (
        "vanilla:loot",
        "plugins.\"vanilla:loot\"",
        "Orewyn does not fill the chests of structures: install the plugin `fallow:loot` for that, and delete this key",
    ),
    (
        "vanilla:fishing",
        "plugins.\"vanilla:fishing\"",
        "Orewyn makes no fish bite: install the plugin `fallow:fishing` for that, and delete this key",
    ),
];

/// Refuses a config whose `[plugins]` names a switch that is gone.
pub(super) fn refuse(names: impl Fn(&str) -> bool) -> Result<(), ConfigError> {
    let found = SWITCHES.iter().find(|(id, ..)| names(id));
    found.map_or(Ok(()), |&(_, key, why)| Err(value(key, why)))
}
