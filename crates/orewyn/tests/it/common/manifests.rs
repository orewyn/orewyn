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
    "host:bus/send",
    "host:entities/write",
    "host:players/state",
];

/// A manifest for a plugin of the world tests: it asks for every permission
/// that the component might link, subscribes to the two world events, and
/// declares `safe` scopes. `kind` is `extension` or `foundation`.
pub fn world(id: &str, kind: &str, safe: &[&str], extra: &str) -> String {
    let perms: Vec<String> = WORLD_PERMS.iter().map(|p| format!("\"{p}\"")).collect();
    let safe: Vec<String> = safe.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"{kind}\"\n\
         [scaling]\nsafe = [{}]\n[permissions]\nrequest = [{}]\n\
         [events.\"orewyn:world/player-entered\"]\n[events.\"orewyn:world/player-left\"]\n{extra}\n",
        safe.join(", "),
        perms.join(", ")
    )
}

/// A manifest for a region test plugin (`test:region-<name>`): it is
/// region-safe, reads the profile of its players and may message them.
/// `extra` is more TOML, for example `[events...]` or `[queries...]`.
pub fn region(name: &str, safe: &[&str], extra: &str) -> String {
    let safe: Vec<String> = safe.iter().map(|s| format!("\"{s}\"")).collect();
    let queries = if name == "visits" {
        "[components.\"test:region-visits\"]\nsize = 4\n\
         [queries.fresh]\nread = [\"host:player/profile\"]\nwithout = [\"test:region-visits\"]\nwrite = [\"test:region-visits\"]\n\
         [queries.players]\nread = [\"host:player/profile\", \"test:region-visits\"]\nwrite = [\"test:region-visits\"]\n"
    } else {
        "[queries.players]\nread = [\"host:player/profile\"]\n"
    };
    format!(
        "id = \"test:region-{name}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [scaling]\nsafe = [{}]\n[permissions]\nrequest = [\"host:log/write\", \"host:players/read\", \
         \"host:players/message\", \"host:bus/send\"]\n{queries}{extra}\n",
        safe.join(", ")
    )
}
