//! The test package of `host:clients`, `host:settings`, `host:display`, `host:menus` and `host:dialogs`.

#![allow(dead_code, reason = "each test file uses some helpers")]

use super::plugins::{self, Dir};
use super::worlds::WORLD_SCOPE;

const ALL: [&str; 64] = [
    "test:hits",
    "test:kicker",
    "test:lightning-stop",
    "test:setback",
    "test:creative",
    "test:info",
    "test:settings",
    "test:config",
    "test:display",
    "test:richtext",
    "test:richevents",
    "test:bossbar",
    "test:board",
    "test:scores",
    "test:team-move",
    "test:particles",
    "test:blocks",
    "test:operator",
    "test:menu",
    "test:kinds",
    "test:anvil",
    "test:station",
    "test:form",
    "test:screens",
    "test:moves",
    "test:payloads",
    "test:pings",
    "test:hands",
    "test:chat",
    "test:commands",
    "test:npc",
    "test:npc-acts",
    "test:builds",
    "test:portal-stop",
    "test:portal-send",
    "test:rest-stop",
    "test:rest-keep",
    "test:sounds",
    "test:traveller",
    "test:pacifist",
    "test:sturdy",
    "test:tablist",
    "test:hide",
    "test:links",
    "test:items-stop",
    "test:items-see",
    "test:items-unworn",
    "test:effects-stop",
    "test:effects-change",
    "test:effects-see",
    "test:fakes",
    "test:changes-see",
    "test:changes-stop",
    "test:environment",
    "test:build-stop",
    "test:build-see",
    "test:build-change",
    "test:build-none",
    "test:packs",
    "test:button",
    "test:death-stop",
    "test:death-keep",
    "test:respawn-stop",
    "test:respawn-send",
];

/// Each test runs at instance, world and region scope.
pub const SCOPES: [&str; 3] = ["", WORLD_SCOPE, "scope = \"region\""];

/// The test package with only `on` turned on, at `scope`.
pub fn only(on: &str, scope: &str) -> Dir {
    only_in(plugins::package_of("orewyn_test_clients"), on, scope)
}

/// The same in a directory that holds more packages than the test package.
pub fn only_in(packages: Dir, on: &str, scope: &str) -> Dir {
    let dir = ALL.iter().fold(packages, |d, id| d.toggle(id, *id == on));
    if scope.is_empty() {
        dir
    } else {
        dir.set(on, scope)
    }
}
