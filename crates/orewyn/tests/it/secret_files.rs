//! The files that hold secrets, the log, a recording or a cluster database: the modes they
//! are created with, and the warning for a secret that other users can read.

#![cfg(unix)]

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

use orewyn::instance::Service;
use orewyn::storage::backup;

use crate::backups::{answers, folder, restore_only};
use crate::cluster::service::{cluster, service_config, start_game};
use crate::common::logs;
use crate::common::plugins::{self, config_text, stage};

const WARNING: &str = "a file that holds a secret is readable by other users";

fn orewyn(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn write(path: &Path, text: &str, mode: u32) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_generated_config_is_for_the_instance_user_only() {
    let dir = tempfile::tempdir().unwrap();
    orewyn(dir.path(), &["--check-plugins"]);
    assert_eq!(mode(&dir.path().join("orewyn.toml")), 0o600);

    let server = dir.path().join("vanilla");
    std::fs::create_dir(&server).unwrap();
    std::fs::write(server.join("server.properties"), "server-port=25565\n").unwrap();
    orewyn(
        dir.path(),
        &["import", "vanilla", "--config", "in/orewyn.toml"],
    );
    assert_eq!(mode(&dir.path().join("in/orewyn.toml")), 0o600);
}

#[tokio::test]
async fn a_log_file_is_not_for_other_users() {
    let dir = tempfile::tempdir().unwrap();
    crate::log_files::run(dir.path(), &config_text(&stage(&[]), ""), "").await;
    let log = mode(&dir.path().join("logs/latest.log"));
    assert_eq!(log | 0o640, 0o640, "{log:o}");
}

#[tokio::test]
async fn a_recording_is_for_the_instance_user_only() {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!(
        "{}\n[replay]\nrecord = true\npath = \"replays/r.orewynrpl\"\n",
        config_text(&stage(&[]), "")
    );
    let recording = dir.path().join("replays/r.orewynrpl");
    crate::log_files::run(dir.path(), &toml, "").await;
    assert_eq!(mode(&recording), 0o600);

    // A recording that an earlier version left readable is replaced.
    write(&recording, "old", 0o644);
    crate::log_files::run(dir.path(), &toml, "").await;
    assert_eq!(mode(&recording), 0o600);
}

#[test]
fn a_start_warns_of_each_secret_file_that_others_can_read() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["forwarding.secret", "management.secret", "tls.key"];
    let config = "[rcon]\npassword = \"correct horse\"\n\
        [forwarding]\nmode = \"velocity\"\n\
        [management]\nenabled = true\nsecret-file = \"management.secret\"\n\
        tls-certificate = \"tls.crt\"\ntls-key = \"tls.key\"\n";
    for (file_mode, warned) in [(0o644, true), (0o640, false)] {
        write(&dir.path().join("orewyn.toml"), config, file_mode);
        for file in files {
            write(&dir.path().join(file), "secret", file_mode);
        }
        let printed = orewyn(dir.path(), &["--check-plugins"]);
        for file in files.into_iter().chain(["orewyn.toml"]) {
            let named = printed
                .lines()
                .any(|l| l.contains(WARNING) && l.contains(file));
            assert_eq!(named, warned, "{file}: {printed}");
        }
    }
}

#[test]
fn a_config_without_a_secret_may_be_readable() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("orewyn.toml"), "max-players = 5\n", 0o644);
    let printed = orewyn(dir.path(), &["--check-plugins"]);
    assert!(!printed.contains(WARNING), "{printed}");
}

/// Every file of the database `name` in `dir`, the WAL files included.
fn database_modes(dir: &Path, name: &str) -> Vec<u32> {
    ["", "-wal", "-shm"]
        .map(|end| mode(&dir.join(format!("{name}{end}"))))
        .to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cluster_database_is_for_the_instance_user_only() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let game = start_game(dir.path(), &service.local_addr().to_string()).await;
    assert_eq!(database_modes(dir.path(), "service.db"), [0o600; 3]);
    assert_eq!(database_modes(dir.path(), "game-1.db"), [0o600; 3]);
    game.shutdown().await;
    service.shutdown().await;
}

#[test]
fn a_start_warns_of_each_cluster_key_and_database_that_others_can_read() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("certs")).unwrap();
    let member = "[cluster]\nname = \"one\"\ncertificates = \"certs\"\n";
    let proxy = "games = { game-1 = \"127.0.0.1:1\" }\n";
    for (role, more, database) in [
        ("game", "", Some("outbox.db")),
        ("service", "", Some("service.db")),
        ("proxy", proxy, None),
    ] {
        let config = format!("mode = \"{role}\"\n{member}{more}");
        write(&dir.path().join("orewyn.toml"), &config, 0o644);
        let secrets = ["certs/one.key", "certs/ca.key"]
            .into_iter()
            .chain(database);
        for (file_mode, warned) in [(0o644, true), (0o640, false)] {
            for file in secrets.clone() {
                write(&dir.path().join(file), "secret", file_mode);
            }
            let printed = orewyn(dir.path(), &["--check-plugins"]);
            for file in secrets.clone() {
                let named = printed
                    .lines()
                    .any(|l| l.contains(WARNING) && l.contains(file));
                assert_eq!(named, warned, "{role} {file}: {printed}");
            }
        }
    }
}

/// The CA's key has no place on an instance, whatever its mode.
#[test]
fn a_start_warns_of_a_ca_key_on_an_instance() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("certs")).unwrap();
    let config = "mode = \"game\"\n[cluster]\nname = \"one\"\ncertificates = \"certs\"\n";
    write(&dir.path().join("orewyn.toml"), config, 0o644);
    let printed = || orewyn(dir.path(), &["--check-plugins"]);
    let without = printed();
    assert!(!without.contains("ca.key"), "{without}");
    write(&dir.path().join("certs/ca.key"), "key", 0o600);
    let kept = printed();
    assert!(
        kept.lines()
            .any(|l| l.contains("the key of the cluster CA") && l.contains("ca.key")),
        "{kept}"
    );
}

/// A backup holds databases as files; a world is a folder.
#[tokio::test(flavor = "multi_thread")]
async fn a_database_in_a_backup_and_a_restored_one_are_for_the_instance_user_only() {
    let dir = tempfile::tempdir().unwrap();
    logs::capture();
    let plugin = plugins::package_of("orewyn_test_database");
    let database = dir.path().join("plugins.db");
    // Without a world table, the restore would lock `worlds/world`, which other tests share.
    let text = format!(
        "{}[database]\nurl = \"sqlite:{}\"\n[worlds.\"orewyn:world\"]\n",
        folder(dir.path()),
        database.display()
    );
    let instance = plugins::start(&plugin, &text).await;
    answers(&instance, "backup", "Made the backup ").await;
    instance.shutdown().await;

    let backups = dir.path().join("backups");
    let made = backups.join(&backup::list(&backups).unwrap()[0]);
    let copies: Vec<_> = std::fs::read_dir(made)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file() && path.extension().is_none())
        .collect();
    assert!(!copies.is_empty());
    for copy in &copies {
        assert_eq!(mode(copy), 0o600, "{}", copy.display());
        // A backup that an earlier version left readable.
        std::fs::set_permissions(copy, Permissions::from_mode(0o644)).unwrap();
    }

    restore_only(dir.path(), &text);
    assert_eq!(mode(&database), 0o600);
}
