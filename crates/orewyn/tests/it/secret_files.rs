//! The files that hold secrets, the log or a recording: the modes they are created with,
//! and the warning for a secret that other users can read.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

use crate::common::plugins::{config_text, stage};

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

#[test]
fn a_start_warns_of_the_keys_of_a_cluster_on_an_instance() {
    let dir = tempfile::tempdir().unwrap();
    let certificates = dir.path().join("cluster-certs");
    std::fs::create_dir(&certificates).unwrap();
    write(
        &dir.path().join("orewyn.toml"),
        "mode = \"game\"\n[cluster]\nname = \"survival\"\n",
        0o644,
    );
    let warnings = |key_mode| {
        write(&certificates.join("survival.key"), "key", key_mode);
        orewyn(dir.path(), &["--check-plugins"])
    };
    let readable = warnings(0o644);
    assert!(
        readable
            .lines()
            .any(|l| l.contains(WARNING) && l.contains("survival.key")),
        "{readable}"
    );
    assert!(!readable.contains("ca.key"), "{readable}");
    // The CA's key has no place on an instance, whatever its mode.
    write(&certificates.join("ca.key"), "key", 0o600);
    let kept = warnings(0o600);
    assert!(!kept.contains(WARNING), "{kept}");
    assert!(
        kept.lines()
            .any(|l| l.contains("the key of the cluster CA") && l.contains("ca.key")),
        "{kept}"
    );
}
