//! Manifest text for the test plugins.

#![allow(dead_code, reason = "each test file uses some helpers")]

/// A manifest with the given extra TOML lines.
pub fn manifest(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{extra}\n")
}

/// A manifest that sets `fields` of the status ping. The test components
/// import the log, so every manifest asks for `host:log/write` and for
/// `perms`; `queries` is more TOML for the manifest.
pub fn pings(id: &str, fields: &[&str], perms: &[&str], queries: &str) -> String {
    let sets: Vec<String> = fields.iter().map(|f| format!("\"{f}\"")).collect();
    let mut all = vec!["host:log/write"];
    all.extend_from_slice(perms);
    let request: Vec<String> = all.iter().map(|p| format!("\"{p}\"")).collect();
    manifest(
        id,
        &format!(
            "[permissions]\nrequest = [{}]\n{queries}\n[events.\"orewyn:status/ping\"]\nsets = [{}]\n",
            request.join(", "),
            sets.join(", ")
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
/// `kind` is `extension` or `foundation`.
pub fn world(id: &str, kind: &str, extra: &str) -> String {
    let perms: Vec<String> = WORLD_PERMS.iter().map(|p| format!("\"{p}\"")).collect();
    format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"{kind}\"\n\
         [permissions]\nrequest = [{}]\n\
         [events.\"orewyn:world/player-entered\"]\n[events.\"orewyn:world/player-left\"]\n{extra}\n",
        perms.join(", ")
    )
}
