//! Manifest text for the test plugins.

#![allow(dead_code, reason = "each test file uses some helpers")]

/// A manifest with the given extra TOML lines.
pub fn manifest(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\n{extra}\n")
}

/// `items` as the elements of a TOML array of strings.
fn quoted(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|i| format!("\"{i}\"")).collect();
    quoted.join(", ")
}

/// A manifest that sets `fields` of the status ping. The test components
/// import the log, so every manifest asks for `host:log/write` and for
/// `perms`; `queries` is more TOML for the manifest.
pub fn pings(id: &str, fields: &[&str], perms: &[&str], queries: &str) -> String {
    let mut all = vec!["host:log/write"];
    all.extend_from_slice(perms);
    manifest(
        id,
        &format!(
            "[permissions]\nrequest = [{}]\n{queries}\n[events.\"orewyn:status/ping\"]\nsets = [{}]\n",
            quoted(&all),
            quoted(fields)
        ),
    )
}

/// Every permission that the world test plugins may use.
pub const WORLD_PERMS: &[&str] = &[
    "host:log/write",
    "host:players/read",
    "host:worlds/read",
    "host:worlds/manage",
    "host:saved-worlds/manage",
    "host:saved-worlds/delete",
    "host:players/message",
    "host:entities/write",
    "host:players/state",
];

/// A manifest for a plugin of the world tests: it asks for every permission
/// that the component might link and subscribes to the two world events.
pub fn world(id: &str, extra: &str) -> String {
    manifest(
        id,
        &format!(
            "[permissions]\nrequest = [{}]\n\
             [events.\"orewyn:world/player-entered\"]\n[events.\"orewyn:world/player-left\"]\n{extra}",
            quoted(WORLD_PERMS)
        ),
    )
}
