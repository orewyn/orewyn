//! The log files of the binary: `log.dir`, rotation, the level of one plugin
//! and player addresses.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::common::manifests::world;
use crate::common::plugins::{config_text, stage};
use crate::common::worlds::TWO_WORLDS;

/// Starts the binary with `toml`, with its console and what it prints piped.
pub(crate) fn spawn(dir: &Path, toml: &str) -> tokio::process::Child {
    command(dir, toml).spawn().unwrap()
}

/// What [`spawn`] starts, for a test that sets more of its environment.
pub(crate) fn command(dir: &Path, toml: &str) -> tokio::process::Command {
    let config = dir.join("orewyn.toml");
    std::fs::write(&config, toml).unwrap();
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_orewyn"));
    command
        .arg("--config")
        .arg(&config)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// Runs the binary with `toml`, types `typed` and then `stop` at its console,
/// and returns what it printed.
pub(crate) async fn run(dir: &Path, toml: &str, typed: &str) -> String {
    let mut child = spawn(dir, toml);
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut console = child.stdin.take().unwrap();
    console.write_all(typed.as_bytes()).await.unwrap();
    console.write_all(b"stop\n").await.unwrap();
    let mut printed = String::new();
    tokio::time::timeout(Duration::from_mins(1), async {
        while let Some(line) = lines.next_line().await.unwrap() {
            printed.push_str(&line);
            printed.push('\n');
        }
        assert!(child.wait().await.unwrap().success(), "{printed}");
    })
    .await
    .expect("the instance stops");
    printed
}

#[tokio::test]
async fn a_run_leaves_a_log_without_the_info_lines_of_a_plugin_at_warn() {
    let dir = tempfile::tempdir().unwrap();
    let plugins = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-counter", ""),
            world("test:world-mover-arena", ""),
        ],
    )])
    .set("test:world-counter", "log-level = \"warn\"");
    let toml = config_text(&plugins, TWO_WORLDS);
    let printed = run(dir.path(), &toml, "").await;
    let file = std::fs::read_to_string(dir.path().join("logs/latest.log")).unwrap();
    for log in [&printed, &file] {
        assert!(log.contains("test:world-mover-arena started"), "{log}");
        assert!(!log.contains("test:world-counter started"), "{log}");
    }
    assert!(!file.contains('\u{1b}'), "no colour codes: {file}");
    for line in file.lines() {
        assert!(line.starts_with("time=2"), "logfmt: {line}");
        assert!(line.contains(" level=") && line.contains(" msg="), "{line}");
    }
}

#[tokio::test]
async fn a_pipe_gets_colours_only_when_asked_and_the_files_never() {
    for (color, painted) in [("auto", false), ("always", true)] {
        let dir = tempfile::tempdir().unwrap();
        let toml = format!(
            "{}\n[log]\ncolor = \"{color}\"\n",
            config_text(&stage(&[]), "")
        );
        let printed = run(dir.path(), &toml, "").await;
        assert_eq!(printed.contains("\u{1b}[32minfo"), painted, "{printed}");
        let file = std::fs::read_to_string(dir.path().join("logs/latest.log")).unwrap();
        assert!(!file.contains('\u{1b}'), "{file}");
    }
}

#[tokio::test]
async fn the_log_rotates_at_the_size_limit_and_old_files_go() {
    let dir = tempfile::tempdir().unwrap();
    let plugins = stage(&[]);
    let toml = format!(
        "{}\n[log]\nmax-size-kib = 1\nmax-files = 2\n",
        config_text(&plugins, "")
    );
    // Each unknown command is a line of the log.
    run(dir.path(), &toml, &"nothing\n".repeat(60)).await;
    let mut rotated = Vec::new();
    for entry in std::fs::read_dir(dir.path().join("logs")).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        assert!(entry.metadata().unwrap().len() <= 1024, "{name}");
        if name != "latest.log" {
            rotated.push(name);
        }
    }
    assert_eq!(rotated.len(), 2, "{rotated:?}");
    assert!(
        !rotated.iter().any(|n| n.ends_with("-1.log")),
        "{rotated:?}"
    );
}

#[tokio::test]
async fn the_files_hide_an_address_unless_the_key_shows_it() {
    for (shown, expected) in [(false, "<ip>"), (true, "203.0.113.7")] {
        let dir = tempfile::tempdir().unwrap();
        let plugins = stage(&[]);
        let toml = format!(
            "{}\n[log]\nplayer-addresses = {shown}\n",
            config_text(&plugins, "")
        );
        // The answer to the command names the address.
        let printed = run(dir.path(), &toml, "ban-ip 203.0.113.7\n").await;
        let file = std::fs::read_to_string(dir.path().join("logs/latest.log")).unwrap();
        for log in [&printed, &file] {
            assert!(log.contains(expected), "{expected}: {log}");
            assert_eq!(log.contains("203.0.113.7"), shown, "{log}");
        }
    }
}

#[tokio::test]
async fn the_files_hide_the_database_url_and_the_forwarding_secret() {
    let dir = tempfile::tempdir().unwrap();
    let plugins = stage(&[]);
    let url = "postgres://orewyn:planted-password@db.invalid/orewyn";
    std::fs::write(dir.path().join("forwarding.secret"), "planted-secret\n").unwrap();
    let toml = format!(
        "{}\n[database]\nurl = \"{url}\"\n[forwarding]\nmode = \"velocity\"\n",
        config_text(&plugins, "")
    );
    // Each unknown command is a line of the log, with what was typed.
    let printed = run(dir.path(), &toml, &format!("planted-secret\n{url}\n")).await;
    let file = std::fs::read_to_string(dir.path().join("logs/latest.log")).unwrap();
    for log in [&printed, &file] {
        assert!(log.contains("<redacted>"), "{log}");
        assert!(!log.contains("planted"), "{log}");
    }
}
