//! The properties that are one key of the config, and those that have none.

use super::Draft;

const ANY: std::ops::RangeInclusive<i64> = i64::MIN..=i64::MAX;
const COUNT: std::ops::RangeInclusive<i64> = 0..=u32::MAX as i64;

/// `true` or `false`, under the same or another name.
const FLAGS: &[(&str, &[&str])] = &[
    ("accepts-transfers", &["allow-transfers"]),
    ("allow-flight", &["allow-flight"]),
    ("broadcast-console-to-ops", &["broadcast-console-to-ops"]),
    ("broadcast-rcon-to-ops", &["broadcast-rcon-to-ops"]),
    ("enable-status", &["enable-status"]),
    ("enforce-whitelist", &["enforce-whitelist"]),
    ("force-gamemode", &["force-gamemode"]),
    ("hide-online-players", &["hide-online-players"]),
    ("log-ips", &["log", "player-addresses"]),
    ("online-mode", &["online-mode"]),
    ("prevent-proxy-connections", &["prevent-proxy-connections"]),
    ("white-list", &["white-list"]),
];

/// Numbers with the bounds that the config takes.
const NUMBERS: &[(&str, &[&str], std::ops::RangeInclusive<i64>)] = &[
    (
        "entity-broadcast-range-percentage",
        &["entity-broadcast-range-percentage"],
        10..=1000,
    ),
    (
        "function-permission-level",
        &["function-permission-level"],
        0..=4,
    ),
    ("max-players", &["max-players"], COUNT),
    ("op-permission-level", &["op-permission-level"], 0..=4),
    ("player-idle-timeout", &["player-idle-timeout"], COUNT),
    ("server-port", &["port"], 0..=65535),
    (
        "simulation-distance",
        &["regions", "simulation-distance-chunks"],
        2..=32,
    ),
    ("spawn-protection", &["spawn-protection"], COUNT),
    ("view-distance", &["worlds", "view-distance"], 2..=32),
];

/// Why Orewyn has no key for a property.
const WITHOUT: &[(&str, &str)] = &[
    (
        "allowed-connection-ids",
        "Orewyn has no list of connection IDs",
    ),
    (
        "enable-jmx-monitoring",
        "there is no Java; see the `[metrics]` table",
    ),
    (
        "enable-legacy-status",
        "pings of clients before 1.7 are not answered",
    ),
    (
        "initial-disabled-packs",
        "`level.dat` of the world says which data packs are off",
    ),
    (
        "initial-enabled-packs",
        "`level.dat` of the world says which data packs are on; one that it does not name is loaded too",
    ),
    (
        "key-rotation-period-seconds",
        "Orewyn has no key rotation setting",
    ),
    ("max-world-size", "set the world border with `worldborder`"),
    (
        "status-contact-details",
        "Orewyn does not send contact details",
    ),
    ("sync-chunk-writes", "Orewyn decides how it writes files"),
    ("text-filtering-config", "Orewyn has no text filter"),
    ("text-filtering-version", "Orewyn has no text filter"),
    (
        "use-native-transport",
        "there is no Java transport to choose",
    ),
];

fn chat_signing(draft: &mut Draft) {
    if let Some(required) = draft.flag("enforce-secure-profile") {
        let signing = if required { "require" } else { "relay" };
        draft.set("enforce-secure-profile", &["chat-signing"], signing);
    }
}

fn region_compression(draft: &mut Draft) {
    if let Some(value) = draft.take("region-file-compression") {
        if ["deflate", "lz4", "none"].contains(&value.as_str()) {
            draft.set(
                "region-file-compression",
                &["worlds", "region-file-compression"],
                value,
            );
        } else {
            let why = format!("`{value}` is not `deflate`, `lz4` or `none`");
            draft.note("region-file-compression", why);
        }
    }
}

/// A negative number is no limit in vanilla, and Orewyn says that with 0. Vanilla's 0 runs no
/// update at all: 1 is the nearest that Orewyn has.
fn chained_updates(draft: &mut Draft) {
    if let Some(n) = draft.number("max-chained-neighbor-updates", ANY) {
        let n = match n {
            0 => 1,
            n => n.clamp(0, i64::from(u32::MAX)),
        };
        draft.set(
            "max-chained-neighbor-updates",
            &["worlds", "max-chained-neighbor-updates"],
            n,
        );
    }
}

/// Carries the plain properties, and names every property that is left.
pub(super) fn apply(draft: &mut Draft) {
    for (name, path) in FLAGS {
        if let Some(flag) = draft.flag(name) {
            draft.set(name, path, flag);
        }
    }
    for (name, path, range) in NUMBERS {
        if let Some(n) = draft.number(name, range.clone()) {
            draft.set(name, path, n);
        }
    }
    if let Some(motd) = draft.take("motd") {
        draft.set("motd", &["motd"], motd);
    }
    if let Some(ip) = draft.take("server-ip") {
        draft.set("server-ip", &["bind"], ip);
    }
    if let Some(mode) = draft.take("gamemode") {
        draft.set("gamemode", &["gamemode"], mode);
    }
    chat_signing(draft);
    region_compression(draft);
    // Vanilla turns both off with a negative number; Orewyn with 0.
    for (name, key) in [
        ("max-tick-time", "max-tick-time-ms"),
        ("pause-when-empty-seconds", "pause-when-empty-seconds"),
        ("chat-spam-threshold-seconds", "chat-spam-threshold-seconds"),
        (
            "command-spam-threshold-seconds",
            "command-spam-threshold-seconds",
        ),
    ] {
        if let Some(n) = draft.number(name, ANY) {
            draft.set(name, &[key], n.clamp(0, i64::from(u32::MAX)));
        }
    }
    chained_updates(draft);
    if let Some(n) = draft.number("network-compression-threshold", -1..=i64::from(i32::MAX)) {
        draft.set(
            "network-compression-threshold",
            &["compression-threshold"],
            n,
        );
    }
    // 0 is no limit in vanilla, and Orewyn always has one.
    if let Some(n) = draft.number("rate-limit", COUNT)
        && n > 0
    {
        draft.set("rate-limit", &["max-packets-per-second"], n);
    }
    name_the_rest(draft);
}

/// Names the properties that Orewyn has no key for, then those that it does not know.
fn name_the_rest(draft: &mut Draft) {
    for (name, why) in WITHOUT {
        if draft.take(name).is_some() {
            draft.note(name, *why);
        }
    }
    for (name, value) in std::mem::take(&mut draft.rest) {
        if !value.is_empty() {
            draft.note(&name, "Orewyn does not know this property");
        }
    }
}
