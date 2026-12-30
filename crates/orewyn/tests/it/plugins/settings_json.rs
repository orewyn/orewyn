//! `config.json`: a plugin reads JSON settings as it reads TOML ones, hears of
//! edits, and a folder has only one settings file.

use crate::common;

use common::answers::{hears_all, seen_until};
use common::clients::only;
use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, nothing_for};
use orewyn::tools::testclient::Seen;

fn said(text: &str) -> [Seen; 1] {
    [Seen::Message(text.to_owned())]
}

fn write(dir: &Dir, path: &str, text: &str) {
    std::fs::write(dir.path.join(path), text).unwrap();
}

#[tokio::test]
async fn json_defaults_are_read_and_an_edit_reaches_the_plugin_without_a_restart() {
    let dir = only("test:json-settings");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    hears_all(&mut ann, &said("joined Some(\"0.5\") sky@3 sword@1")).await;
    let folder = dir.path.join("test.json-settings");
    assert!(folder.join("config.json").is_file());

    let edit = "{\"max-speed\": 0.9,\n \"arena\": {\"names\": [\"pit\", \"cave\"]}}";
    write(&dir, "test.json-settings/config.json", edit);
    hears_all(&mut ann, &said("config.json Some(\"0.9\") cave@2 sword@1")).await;

    // The settings stay; the other file of the same look says that it changed.
    write(&dir, "test.json-settings/config.json", "{\"max-speed\": ");
    write(
        &dir,
        "test.json-settings/kits/pvp.json",
        "{\"items\": [\"bow\"]}",
    );
    hears_all(&mut ann, &said("kits/pvp.json Some(\"0.9\") cave@2 bow@1")).await;

    // Another format replaces the file, with no restart.
    std::fs::remove_file(folder.join("config.json")).unwrap();
    write(&dir, "test.json-settings/config.toml", "max-speed = 2\n");
    let ends = |s: &Seen| matches!(s, Seen::Message(last) if last.contains("Some(\"2\")"));
    let changed = seen_until(&mut ann, |got| got.last().is_some_and(ends)).await;
    nothing_for(&mut ann, 800, |_| true).await;
    let Some(Seen::Message(last)) = changed.last() else {
        panic!("{changed:?}")
    };
    assert!(last.contains("Some(\"2\")"), "{last}");
    instance.shutdown().await;
}

/// The admin's `config.json` keeps the plugin's default `config.toml` away, and
/// a child ID would read it the same way.
#[tokio::test]
async fn an_admins_json_file_replaces_a_toml_default() {
    let dir = only("test:settings").file("test:settings", "config.json", "{\"max-speed\": 0.7}");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    hears_all(&mut ann, &said("Some(0.7) None [max-speed]")).await;
    assert!(!dir.path.join("test.settings/config.toml").exists());
    instance.shutdown().await;
}

#[tokio::test]
async fn two_settings_files_stop_the_start_and_both_are_named() {
    let dir = only("test:settings")
        .file("test:settings", "config.json", "{}")
        .file("test:settings", "config.toml", "");
    let Err(error) = plugins::try_start(&dir, TWO_WORLDS, Vec::new()).await else {
        panic!("the instance started")
    };
    let error = error.to_string();
    assert!(
        error.contains("config.toml") && error.contains("config.json"),
        "{error}"
    );
}

#[tokio::test]
async fn a_child_reads_the_values_of_a_parent_in_the_other_format() {
    let dir = only("test:settings/child")
        .file("test:settings", "config.toml", "max-speed = 0.7\n")
        .file("test:settings/child", "config.json", "{\"alerts\": true}");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    hears_all(&mut ann, &said("child Some(\"true\") Some(\"0.7\")")).await;
    instance.shutdown().await;
}

/// A start says where a file is wrong and never what the line holds.
#[tokio::test]
async fn a_json_file_that_does_not_parse_stops_the_start_by_file_line_and_column() {
    let text = "{\n  \"password\": \"hunter22\" x\n}";
    let dir = only("test:settings").file("test:settings", "config.json", text);
    let Err(error) = plugins::try_start(&dir, TWO_WORLDS, Vec::new()).await else {
        panic!("the instance started")
    };
    let error = error.to_string();
    assert!(error.contains("config.json"), "{error}");
    assert!(error.contains("line 2, column 26"), "{error}");
    assert!(!error.contains("hunter22"), "{error}");
}
