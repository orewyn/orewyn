//! The registry entries and tags that a plugin adds, as a client and an operator meet them.

use std::path::Path;

use orewyn::kernel::PluginInstance;
use orewyn::plugin::host::{Idle, NativeContext, NativePlugin};
use orewyn::plugin::wasm_with_data;
use orewyn::tools::testclient::Configured;

use crate::common;
use crate::pack_content::{join, tag};

use common::logs;
use common::plugins::{self, Dir};
use common::reload;

const MAY_ADD: &str = "[permissions]\nrequest = [\"host:registry/write\"]\n";

fn manifest(id: &str, permissions: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\n{permissions}")
}

fn song(range: u32) -> String {
    format!(
        r#"{{"sound_event": "minecraft:music_disc.11", "use_duration": 1.0, "range": {range}.0,
            "description": {{"translate": "t.a"}}}}"#
    )
}

const ZAPS: (&str, &str) = (
    "data/t/tags/instrument/zaps.json",
    r#"{"values": ["t:zap"]}"#,
);

/// A native plugin that only declares files.
struct Declares {
    manifest: String,
    files: Vec<(String, String)>,
}

impl Declares {
    fn boxed(id: &str, permissions: &str, files: &[(&str, &str)]) -> Box<dyn NativePlugin> {
        Box::new(Self {
            manifest: manifest(id, permissions),
            files: files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
                .collect(),
        })
    }
}

impl NativePlugin for Declares {
    fn manifest(&self) -> &str {
        &self.manifest
    }

    fn data(&self) -> Vec<(String, String)> {
        self.files.clone()
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new(Idle))
    }
}

fn approved(ids: &[&str]) -> Dir {
    let dir = plugins::stage(&[]);
    ids.iter()
        .fold(dir, |dir, id| dir.approve(id, &["host:registry/write"]))
}

fn instruments(seen: &Configured) -> Vec<&str> {
    let (_, entries) = seen
        .entries
        .iter()
        .find(|(r, _)| r == "minecraft:instrument")
        .unwrap();
    entries.iter().map(|(id, _)| id.as_str()).collect()
}

#[tokio::test]
async fn a_client_gets_the_entries_and_tags_of_a_plugin() {
    let zap = song(9);
    let natives = vec![Declares::boxed(
        "t:music",
        MAY_ADD,
        &[("data/t/instrument/zap.json", &zap), ZAPS],
    )];
    let instance = plugins::start_with(&approved(&["t:music"]), "", natives).await;
    let (_, seen) = join(&instance).await;
    let all = instruments(&seen);
    assert_eq!(all.last(), Some(&"t:zap"));
    let number = i32::try_from(all.len() - 1).unwrap();
    assert_eq!(tag(&seen, "minecraft:instrument", "t:zaps"), [number]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_with_a_wrong_file_does_not_load_and_the_log_names_it() {
    logs::capture();
    let good = song(9);
    let natives = vec![
        Declares::boxed(
            "t:unasked",
            "",
            &[("data/t/instrument/unasked.json", &good)],
        ),
        Declares::boxed(
            "t:outside",
            MAY_ADD,
            &[("data/other/instrument/a.json", &good)],
        ),
        Declares::boxed("t:broken", MAY_ADD, &[("data/t/instrument/b.json", "{}")]),
        Declares::boxed(
            "t:tagger",
            MAY_ADD,
            &[(
                "data/t/tags/instrument/c.json",
                r#"{"values": ["t:no_such"]}"#,
            )],
        ),
        Declares::boxed("t:music", MAY_ADD, &[("data/t/instrument/zap.json", &good)]),
    ];
    let dir = approved(&["t:outside", "t:broken", "t:tagger", "t:music"]);
    let instance = plugins::start_with(&dir, "", natives).await;

    let report = instance.load_report();
    assert_eq!(report.loaded, ["t:music"]);
    for (plugin, file) in [
        ("t:unasked", "data/t/instrument/unasked.json"),
        ("t:outside", "data/other/instrument/a.json"),
        ("t:broken", "data/t/instrument/b.json"),
        ("t:tagger", "data/t/tags/instrument/c.json"),
    ] {
        let line = ["does not load", plugin, file];
        assert!(logs::has_line(&line), "{plugin}: {:#?}", logs::lines());
        assert!(report.disabled.iter().any(|(id, _)| id == plugin));
    }
    let (_, seen) = join(&instance).await;
    let all = instruments(&seen);
    assert!(all.contains(&"t:zap"));
    assert!(!all.contains(&"t:unasked") && !all.contains(&"other:a"));
    instance.shutdown().await;
}

#[tokio::test]
async fn two_plugins_that_add_one_entry_are_a_conflict() {
    let zap = song(9);
    let files = [("data/t/instrument/zap.json", zap.as_str())];
    let natives = vec![
        Declares::boxed("t:one", MAY_ADD, &files),
        Declares::boxed("t:two", MAY_ADD, &files),
    ];
    let refused = plugins::try_start(&approved(&["t:one", "t:two"]), "", natives).await;
    let error = format!("{:#}", refused.err().expect("a conflict"));
    assert!(
        error.contains("t:one and t:two both add the registry entry"),
        "{error}"
    );
}

fn status() -> String {
    manifest("test:status", MAY_ADD) + "[provides]\n\"orewyn:server-list-status/api\" = \"1.0.0\"\n"
}

/// Writes `package` again with an entry of `range` blocks.
fn add_song(package: &Path, plain: &[u8], range: u32) {
    let entry = serde_json::from_str(&song(range)).unwrap();
    let files = [("data/test/instrument/zap.json".to_owned(), entry)];
    let bytes = wasm_with_data(plain, &files.into_iter().collect()).unwrap();
    std::fs::write(package, bytes).unwrap();
}

#[tokio::test]
async fn a_reload_keeps_the_entries_and_refuses_a_change_of_them() {
    logs::capture();
    let dir = plugins::stage(&[("orewyn_test_status", &[status()])]);
    let file = dir.path.join("0-orewyn_test_status.wasm");
    let plain = std::fs::read(&file).unwrap();
    add_song(&file, &plain, 9);
    let running = reload::start(dir, "").await;
    let report = running.instance.load_report();
    assert_eq!(report.loaded, ["test:status"], "{:?}", report.disabled);

    let from = logs::lines().len();
    running.touch_package("0-orewyn_test_status");
    assert!(running.reload_applied(from, "test:status").await);

    add_song(&file, &plain, 10);
    running
        .wait_for_log(&["changes its registry entries", "restart"])
        .await;
    running.shutdown().await;
}
