#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use super::{import, properties};
use crate::config::{ChatSigning, Config, ProxyConnections, RegionCompression};

const FRESH: &str = include_str!("../../tests/fixtures/vanilla-server/server.properties");

fn config(text: &str) -> (Config, Vec<String>) {
    let imported = import(Path::new("/srv/vanilla"), text).unwrap();
    let names = imported.not_carried.into_iter().map(|(n, _)| n).collect();
    (Config::from_toml(&imported.config).unwrap(), names)
}

#[test]
fn a_fresh_server_makes_three_worlds() {
    let (config, not_carried) = config(FRESH);
    let worlds: Vec<_> = config.worlds.worlds.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(
        worlds,
        [
            "orewyn:world",
            "orewyn:world_nether",
            "orewyn:world_the_end"
        ]
    );
    assert_eq!(config.worlds.default, "orewyn:world");
    assert_eq!(config.motd, "A Minecraft Server");
    assert!(config.white_list);
    assert!(config.management.is_none() && config.rcon.is_none());
    assert_eq!(config.chat_signing, ChatSigning::Require);
    assert!(!not_carried.contains(&"enforce-secure-profile".to_owned()));
    assert!(!not_carried.iter().any(|n| n.starts_with("resource-pack")));
}

#[test]
fn enforce_secure_profile_becomes_chat_signing() {
    for (profile, signing) in [
        ("true", ChatSigning::Require),
        ("false", ChatSigning::Relay),
    ] {
        let (config, not_carried) = config(&format!("enforce-secure-profile={profile}\n"));
        assert_eq!(config.chat_signing, signing);
        assert!(not_carried.is_empty(), "{not_carried:?}");
    }
}

#[test]
fn prevent_proxy_connections_is_carried() {
    let (config, not_carried) = config("prevent-proxy-connections=true\n");
    assert_eq!(config.proxy_connections, ProxyConnections::Prevented);
    assert!(not_carried.is_empty(), "{not_carried:?}");
}

#[test]
fn region_file_compression_is_carried() {
    for (value, compression) in [
        ("deflate", RegionCompression::Deflate),
        ("lz4", RegionCompression::Lz4),
        ("none", RegionCompression::None),
    ] {
        let (config, not_carried) = config(&format!("region-file-compression={value}\n"));
        assert_eq!(config.worlds.region_file_compression, compression);
        assert!(not_carried.is_empty(), "{not_carried:?}");
    }
    let (config, not_carried) = config("region-file-compression=zstd\n");
    assert_eq!(
        config.worlds.region_file_compression,
        RegionCompression::Deflate
    );
    assert_eq!(not_carried, ["region-file-compression"]);
}

#[test]
fn no_property_of_a_fresh_server_is_unknown() {
    let imported = import(Path::new("/srv/vanilla"), FRESH).unwrap();
    let unknown: Vec<_> = imported
        .not_carried
        .iter()
        .filter(|(_, why)| why.contains("does not know"))
        .collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn changed_properties_are_carried() {
    let text = "motd=Caf\\u00e9\nserver-port=25000\nview-distance=6\nlevel-type=minecraft\\:flat\n\
                generator-settings={\"layers\"\\:[{\"block\"\\:\"minecraft\\:sand\",\"height\"\\:3}]}\n\
                enable-rcon=true\nrcon.password=hunter2hunter2\nmax-tick-time=-1\nnonsense=1\n\
                function-permission-level=3\n";
    let (config, not_carried) = config(text);
    assert_eq!(config.motd, "Café");
    assert_eq!(config.bind.port(), 25000);
    assert_eq!(config.worlds.view_distance, 6);
    assert!(config.rcon.is_some());
    assert_eq!(config.max_tick_time, None);
    assert_eq!(config.function_permission_level, 3);
    assert_eq!(not_carried, ["enable-rcon", "nonsense"]);
}

#[test]
fn the_limit_on_chained_neighbour_updates_is_carried() {
    for (property, key) in [("500", 500), ("-1", 0), ("0", 1)] {
        let (config, not_carried) = config(&format!("max-chained-neighbor-updates={property}\n"));
        assert_eq!(
            config.worlds.max_chained_neighbor_updates, key,
            "{property}"
        );
        assert!(not_carried.is_empty(), "{not_carried:?}");
    }
}

#[test]
fn what_cannot_be_carried_is_named() {
    let text = "level-type=minecraft\\:debug_all_block_states\nenable-rcon=true\nrcon.password=x\n\
                max-players=many\nresource-pack=http\\://example.com/a.zip\n\
                management-server-enabled=true\n";
    let (config, not_carried) = config(text);
    assert!(config.rcon.is_none() && config.management.is_none());
    assert_eq!(
        not_carried,
        [
            "enable-rcon",
            "level-type",
            "management-server-enabled",
            "max-players",
            "resource-pack"
        ]
    );
}

#[test]
fn the_reasons_say_what_orewyn_does() {
    let imported = import(Path::new("/srv/vanilla"), FRESH).unwrap();
    let why = (imported.not_carried.iter()).find(|(n, _)| n == "initial-enabled-packs");
    assert!(
        why.is_some_and(|(_, w)| w.contains("`level.dat`")),
        "{why:?}"
    );
    let (_, not_carried) = config("initial-disabled-packs=file/extra\n");
    assert_eq!(not_carried, ["initial-disabled-packs"]);
}

#[test]
fn the_management_protocol_is_not_opened_beyond_this_machine() {
    for (host, noted) in [
        ("0.0.0.0", true),
        ("localhost", false),
        ("127.0.0.1", false),
    ] {
        let text = format!(
            "management-server-enabled=true\nmanagement-server-host={host}\n\
             management-server-tls-enabled=false\nmanagement-server-port=25585\n\
             management-server-secret=0123456789abcdef0123456789abcdef01234567\n"
        );
        let (config, not_carried) = config(&text);
        let bind = config.management.unwrap().bind;
        assert!(bind.ip().is_loopback(), "{host} became {bind}");
        let expected: &[&str] = if noted {
            &["management-server-host"]
        } else {
            &[]
        };
        assert_eq!(not_carried, expected, "{host}");
    }
}

#[test]
fn java_escapes_are_read() {
    let pairs = properties::parse("# c\n! c\na\\=b=c\\:d\ne : \\ud83d\\ude00\n");
    assert_eq!(pairs.get("a=b").map(String::as_str), Some("c:d"));
    assert_eq!(pairs.get("e").map(String::as_str), Some("😀"));
}

proptest::proptest! {
    #[test]
    fn any_properties_are_imported_or_refused(
        text in proptest::prelude::any::<String>(),
        key in "level-name|level-type|generator-settings|server-port|max-players|resource-pack|text-filtering-config",
        value in proptest::prelude::any::<String>(),
    ) {
        let server = Path::new("/fuzz/server");
        let _ = import(server, &text);
        let _ = import(server, &format!("{key}={value}\n{text}"));
    }
}

/// orewyn/orewyn#2841: both spam limits are carried, and vanilla's "off" stays off.
#[test]
fn the_spam_limits_are_carried_over() {
    let (config, not_carried) =
        config("chat-spam-threshold-seconds=30\ncommand-spam-threshold-seconds=-1\n");
    assert_eq!(config.chat_spam_threshold_seconds, 30);
    assert_eq!(config.command_spam_threshold_seconds, 0);
    assert!(not_carried.is_empty(), "{not_carried:?}");
}
