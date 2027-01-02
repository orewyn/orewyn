//! The security defaults of the config, pinned, and what tells that they are off.

use std::sync::Arc;

use orewyn::clock::SystemClock;
use std::time::Duration;

use orewyn::config::{Config, ConfigFile, DatabaseFile, DatabaseSettings};
use orewyn::net::auth::session::SessionService;

use crate::common;
use crate::common::logs;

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
        ("plugin-limits.soft-deadline-ms", "5"),
        ("plugin-limits.hard-deadline-ms", "20"),
        ("plugin-limits.memory-mib", "64"),
        ("plugin-limits.job-deadline-ms", "10000"),
        ("plugin-limits.traps-before-pause", "3"),
        ("plugin-limits.entities", "1024"),
        ("events.inspector.enabled", "false"),
        ("http.enabled", "false"),
        ("http.bind", "\"127.0.0.1\""),
        ("http.max-connections-per-address", "16"),
        ("rcon.enabled", "false"),
        ("rcon.bind", "\"127.0.0.1\""),
        ("query.enabled", "false"),
        ("query.bind", "\"127.0.0.1\""),
        ("metrics.enabled", "false"),
        ("metrics.bind", "\"127.0.0.1\""),
        ("health.enabled", "false"),
        ("health.bind", "\"127.0.0.1\""),
        ("otlp.logs", "false"),
        ("otlp.metrics", "false"),
        ("otlp.traces", "false"),
        ("otlp.endpoint", "\"\""),
        ("replay.record", "false"),
        ("management.enabled", "false"),
        ("management.bind", "\"127.0.0.1\""),
        ("management.tls", "true"),
        ("mode", "\"standalone\""),
        ("cluster.listen", "\"127.0.0.1:25566\""),
        ("plugins.approve-all-permissions", "false"),
    ];
    for (key, value) in pinned {
        assert_eq!(
            orewyn::config::default_of(key).as_deref(),
            Some(value),
            "the default of `{key}` changed"
        );
    }
}

/// A plugin's table has no default in [`orewyn::config::default_of`], so this
/// reads a config that names a plugin and says nothing about its limits.
#[test]
fn no_plugin_raises_its_limits_unless_the_admin_says_so() {
    let text = "[plugins]\napprove-all-permissions = true\n\
                [plugins.\"test:any\"]\nenabled = true\n";
    let config = Config::from_toml(text).unwrap();
    assert!(config.plugins.raised.is_empty());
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

#[tokio::test]
async fn an_unencrypted_admin_listener_off_loopback_is_warned_of() {
    logs::capture();
    let secret = "a".repeat(40);
    for (bind, warns) in [("127.0.0.1", false), ("0.0.0.0", true)] {
        let instance = common::start(&format!(
            "online-mode = false\n\
             [rcon]\nenabled = true\nbind = \"{bind}\"\nport = 0\npassword = \"hunter2-planted\"\n\
             [management]\nenabled = true\nbind = \"{bind}\"\nport = 0\ntls = false\nsecret = \"{secret}\"\n"
        ))
        .await;
        for (key, addr) in [
            ("rcon.bind", instance.rcon_addr()),
            ("management.bind", instance.management_addr()),
        ] {
            // The port tells this instance's lines from those of other tests.
            let port = format!("server.port={}", addr.expect("it listens").port());
            assert_eq!(logs::has_line(&["WARN", key, &port]), warns, "{key} {bind}");
        }
    }
}

#[test]
fn debug_of_the_database_settings_holds_no_password() {
    let url = "postgres://orewyn:planted-password@db.invalid/orewyn".to_owned();
    let file = DatabaseFile {
        url: url.clone(),
        ..DatabaseFile::default()
    };
    let settings = DatabaseSettings {
        url,
        max_connections: 1,
        timeout: Duration::from_secs(1),
    };
    for text in [format!("{file:?}"), format!("{settings:?}")] {
        assert!(!text.contains("planted-password"), "{text}");
    }
}

#[test]
fn debug_output_shows_no_credential_of_the_discovery_url() {
    let url = "https://name:planted@discovery.example/planted?key=planted";
    let text = format!("services-discovery-url = {url:?}");
    let file: ConfigFile = toml::from_str(&text).unwrap();
    let config = Config::from_toml(&text).unwrap();
    let service = SessionService::new(url, Duration::from_secs(1), Arc::new(SystemClock)).unwrap();
    for shown in [
        format!("{file:?}"),
        format!("{config:?}"),
        format!("{service:?}"),
    ] {
        assert!(!shown.contains("planted"), "{shown}");
    }
}
