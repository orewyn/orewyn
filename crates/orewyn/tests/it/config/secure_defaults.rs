//! The security defaults of the config, pinned, and what tells that they are off.

use orewyn::config::Config;

/// The defaults that keep a fresh instance safe on the open internet
/// ([security standards](../../../../docs/design/security.md#secure-defaults)).
/// A change to one of them needs an ADR and a change to this table.
#[test]
fn the_security_defaults_are_pinned() {
    let pinned = [
        ("online-mode", "true"),
        ("allow-transfers", "false"),
        ("max-connections", "1024"),
        ("max-connections-per-address", "8"),
        ("keep-alive-timeout-ms", "30000"),
        ("login-timeout-ms", "30000"),
        ("pre-play-timeout-ms", "60000"),
        ("max-packets-per-second", "500"),
        ("max-logins-per-address-per-minute", "60"),
        ("proxy-protocol-trusted", "[]"),
        (
            "services-discovery-url",
            "\"https://discovery.minecraftservices.com/minecraft/client\"",
        ),
        ("session-timeout-ms", "10000"),
        ("plugin-limits.hard-deadline-ms", "20"),
        ("plugin-limits.memory-mib", "64"),
        ("plugin-limits.job-deadline-ms", "10000"),
        ("plugin-limits.traps-before-disable", "3"),
        ("plugin-limits.entities", "1024"),
        ("events.inspector.enabled", "false"),
        ("http.enabled", "false"),
        ("http.bind", "\"127.0.0.1\""),
        ("query.enabled", "false"),
        ("query.bind", "\"127.0.0.1\""),
        ("metrics.enabled", "false"),
        ("metrics.bind", "\"127.0.0.1\""),
        ("otlp.metrics", "false"),
        ("replay.record", "false"),
        ("management.enabled", "false"),
        ("management.bind", "\"127.0.0.1\""),
        ("management.tls", "true"),
        ("mode", "\"standalone\""),
        ("cluster.listen", "\"127.0.0.1:25566\""),
        // The one default that is open on purpose, until 0.7.1 closes it
        // ([ADR 0063](../../../../docs/adr/0063-approve-all-permissions-by-default.md)).
        ("plugins.approve-all-permissions", "true"),
    ];
    for (key, value) in pinned {
        assert_eq!(
            orewyn::config::default_of(key).as_deref(),
            Some(value),
            "the default of `{key}` changed"
        );
    }
}

#[test]
fn offline_mode_means_that_nobody_checks_the_players() {
    let offline = |text: &str| Config::from_toml(text).unwrap().offline_mode();
    assert!(!offline(""));
    assert!(offline("online-mode = false"));
    assert!(!offline(
        "online-mode = false\n[forwarding]\nmode = \"velocity\"\nsecret-file = \"proxy.secret\""
    ));
}
