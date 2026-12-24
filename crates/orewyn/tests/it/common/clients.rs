//! The test package of `host:clients`, `host:settings`, `host:display`, `host:menus` and `host:dialogs`.

#![allow(dead_code, reason = "each test file uses some helpers")]

use super::plugins::{self, Dir};
use super::worlds::WORLD_SCOPE;

const ALL: [&str; 42] = [
    "test:kicker",
    "test:setback",
    "test:creative",
    "test:info",
    "test:settings",
    "test:display",
    "test:bossbar",
    "test:board",
    "test:particles",
    "test:blocks",
    "test:operator",
    "test:menu",
    "test:form",
    "test:moves",
    "test:payloads",
    "test:pings",
    "test:hands",
    "test:chat",
    "test:commands",
    "test:npc",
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
    "test:build-stop",
    "test:build-see",
    "test:build-change",
    "test:build-none",
    "test:items-unworn",
    "test:fakes",
    "test:changes-see",
    "test:changes-stop",
];

/// Each test runs at instance, world and region scope.
pub const SCOPES: [&str; 3] = ["", WORLD_SCOPE, "scope = \"region\""];

/// The test package with only `on` turned on, at `scope`.
pub fn only(on: &str, scope: &str) -> Dir {
    let dir = ALL
        .iter()
        .fold(plugins::package_of("orewyn_test_clients"), |d, id| {
            d.toggle(id, *id == on)
        });
    if scope.is_empty() {
        dir
    } else {
        dir.set(on, scope)
    }
}
