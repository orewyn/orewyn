//! An instance starts from the `server.properties` it has, under `orewyn.toml`
//! (ADR-2818).

mod binary;

use std::path::Path;

use orewyn::config::{Config, ConfigError};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common::clock::{count_ticks, fast};
use crate::world_settings::{CREATIVE, joined};

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
const PASSWORD: &str = "correct-horse-battery";
const SECRET: &str = "0123456789abcdef0123456789abcdef01234567";
const OWN_SECRET: &str = "ffffffffffffffffffffffffffffffffffffffff";
const LISTEN: &str = "server-ip=127.0.0.1\nserver-port=0\nonline-mode=false\n";

/// `orewyn.toml` and `server.properties` in a folder of their own.
fn folder(toml: &str, properties: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("orewyn.toml"), toml).unwrap();
    std::fs::write(dir.path().join("server.properties"), properties).unwrap();
    dir
}

fn load(dir: &Path) -> Result<Config, ConfigError> {
    Config::load_beside(&dir.join("orewyn.toml"), &dir.join("server.properties"))
}

/// The MOTD, the maximum of players and the game mode of a new player.
async fn seen(dir: &Path) -> (String, i64, u8) {
    let mut config = fast(load(dir).unwrap());
    config.plugins.dir = dir.join("plugins");
    let instance = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = ping.status().await.unwrap();
    // The game mode of a new player arrives after the join packet.
    let (_player, mode) = joined(&instance, "Ann").await;
    instance.shutdown().await;
    let motd = status["description"]["text"].as_str().unwrap().to_owned();
    (motd, status["players"]["max"].as_i64().unwrap(), mode)
}

#[tokio::test]
async fn a_client_sees_the_properties_and_orewyn_toml_wins_even_with_a_default() {
    // A player of the void is a spectator, so the world has ground.
    let toml =
        format!("data-dir = {DATA:?}\n[worlds.\"orewyn:world\"]\ngenerator = \"orewyn:flat\"\n");
    let properties = format!("{LISTEN}motd=From vanilla\nmax-players=7\ngamemode=creative\n");
    let dir = folder(&toml, &properties);
    assert_eq!(
        seen(dir.path()).await,
        ("From vanilla".to_owned(), 7, CREATIVE)
    );

    // Both values are the defaults.
    let toml = format!("max-players = 20\ngamemode = \"survival\"\n{toml}");
    let dir = folder(&toml, &properties);
    assert_eq!(seen(dir.path()).await, ("From vanilla".to_owned(), 20, 0));
}

#[test]
fn the_start_takes_no_world_and_keeps_the_default_one() {
    let dir = folder(
        "",
        "level-name=old\nlevel-seed=4\nview-distance=6\nhardcore=true\n",
    );
    let config = load(dir.path()).unwrap();
    assert_eq!(config.worlds.worlds, Config::default().worlds.worlds);
    assert!(config.worlds.fallback);
    assert_eq!(config.worlds.view_distance, 6);
}

#[test]
fn an_instance_of_a_cluster_does_not_read_the_file() {
    for mode in ["proxy", "game"] {
        let toml = format!("mode = {mode:?}\n[cluster]\nname = \"one\"\n");
        let dir = folder(&toml, "max-players=7\nserver-ip=not an address\n");
        // The cluster table may want more than this; the file is not read first.
        match load(dir.path()) {
            Ok(config) => assert!(config.server_properties.is_none(), "{mode}"),
            Err(error) => assert!(!error.to_string().contains("server.properties"), "{error}"),
        }
    }
}

#[test]
fn a_secret_of_orewyn_toml_wins_in_either_form() {
    let properties = format!(
        "management-server-enabled=true\nmanagement-server-tls-enabled=false\n\
         management-server-secret={SECRET}\n"
    );
    for own in [
        format!("secret = \"{OWN_SECRET}\""),
        "secret-file = \"management.secret\"".to_owned(),
    ] {
        let dir = folder(&format!("[management]\n{own}\n"), &properties);
        let config = load(dir.path()).unwrap();
        let management = config.management.unwrap();
        assert_ne!(management.secret.as_deref(), Some(SECRET), "{own}");
        assert!(!config.server_properties.unwrap().secret);
    }
}

#[test]
fn rcon_query_and_management_listen_on_this_machine() {
    let properties = format!(
        "enable-rcon=true\nrcon.password={PASSWORD}\nenable-query=true\n\
         management-server-enabled=true\nmanagement-server-host=0.0.0.0\n\
         management-server-tls-enabled=false\nmanagement-server-secret={SECRET}\n"
    );
    let config = load(folder("", &properties).path()).unwrap();
    assert!(config.rcon.unwrap().bind.ip().is_loopback());
    assert!(config.query.unwrap().ip().is_loopback());
    assert!(config.management.unwrap().bind.ip().is_loopback());
}

#[test]
fn a_password_of_orewyn_toml_serves_the_rcon_of_the_properties() {
    let toml = format!("[rcon]\npassword = {PASSWORD:?}\n");
    let dir = folder(&toml, "enable-rcon=true\nrcon.password=\n");
    assert!(load(dir.path()).unwrap().rcon.is_some());
    // And a reload reads a file that is only valid over the properties.
    let toml = "[rcon]\nenabled = true\n";
    let dir = folder(
        toml,
        &format!("enable-rcon=true\nrcon.password={PASSWORD}\n"),
    );
    let config = load(dir.path()).unwrap();
    assert!(Config::from_toml(toml).is_err());
    let again = Config::from_toml_over(toml, config.server_properties.as_ref()).unwrap();
    assert_eq!(again.rcon, config.rcon);
}

#[test]
fn a_refused_value_names_the_property_and_the_file() {
    let dir = folder("", "gamemode=hardest\n");
    let error = load(dir.path()).unwrap_err().to_string();
    assert!(error.contains("`gamemode`"), "{error}");
    assert!(error.contains("server.properties"), "{error}");
}

#[test]
fn the_start_and_the_import_give_the_same_config_but_for_the_worlds() {
    let fixture =
        include_str!("../../../../orewyn-config/tests/fixtures/vanilla-server/server.properties");
    let properties = format!(
        "{fixture}\nmotd=Same\nenable-rcon=true\nrcon.password={PASSWORD}\nenable-query=true\n\
         max-players=7\nlevel-type=minecraft\\:flat\n"
    );
    let dir = folder("", &properties);
    let imported = orewyn::config::import(Path::new(""), &properties).unwrap();
    let mut imported = Config::from_toml(&imported.config).unwrap();
    let started = load(dir.path()).unwrap();
    let view_distance = imported.worlds.view_distance;
    imported.worlds = Config::default().worlds;
    imported.worlds.view_distance = view_distance;
    imported.holds_secrets = false;
    imported.source.clone_from(&started.source);
    imported.upgraded_from = started.upgraded_from;
    imported
        .server_properties
        .clone_from(&started.server_properties);
    assert_eq!(started, imported);
}
