//! `ctx.add_setting` on JSON and YAML files: what the admin wrote stays, a key
//! that is set is left alone, a replay repeats the change and the folder's
//! limit holds.

use crate::common::clock;
use std::time::Duration;

use crate::common;

use common::clients::only;
use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, until};
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::tools::testclient::{Seen, TestClient};

const JSON: &str = "{\n  \"speed\": 2,\n  \"arena\": {\n    \"names\": [\"pit\"]\n  }\n}\n";
const JSON_ADDED: &str =
    "{\n  \"speed\": 2,\n  \"arena\": {\n    \"names\": [\"pit\"],\n    \"size\": 8\n  }\n}\n";
const YAML: &str = "# mine\narena:\n  names: [pit] # one\n\n# fast\nspeed: 2\n";
const YAML_ADDED: &str = "# mine\narena:\n  names: [pit] # one\n  # Players in an arena.\n  size: 8\n\n# fast\nspeed: 2\n";

/// What the plugin says of `config.toml`, `kits.json` and `kits.yml`.
fn said(results: [&str; 3]) -> Vec<Seen> {
    ["config.toml", "kits.json", "kits.yml"]
        .iter()
        .zip(results)
        .map(|(path, result)| Seen::Message(format!("{path} {result}")))
        .collect()
}

/// The plugin with the admin's `settings` file and the two other files.
fn folder(settings: (&str, &str)) -> Dir {
    only("test:add-settings")
        .file("test:add-settings", settings.0, settings.1)
        .file("test:add-settings", "kits.json", JSON)
        .file("test:add-settings", "kits.yml", YAML)
}

fn text(dir: &Dir, name: &str) -> String {
    std::fs::read_to_string(dir.path.join("test.add-settings").join(name)).unwrap()
}

async fn becomes(dir: &Dir, name: &str, want: &str) {
    let mut tries = 0;
    while text(dir, name) != want {
        tries += 1;
        assert!(tries < 100, "{name}: {}", text(dir, name));
        clock::sleep(Duration::from_millis(100)).await;
    }
}

/// The three answers that a player who joins gets.
async fn heard(client: &mut TestClient) -> Vec<Seen> {
    let said = |s: &Seen| matches!(s, Seen::Message(_));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let mut got = until(client, read, |got| {
        got.iter().filter(|s| said(s)).count() >= 3
    })
    .await;
    got.retain(said);
    got
}

/// The call names `config.toml`; the key goes to the file that the admin has.
#[tokio::test]
async fn a_key_is_added_to_json_and_yaml_files_once() {
    for (name, old, new) in [
        ("config.json", JSON, JSON_ADDED),
        ("config.yml", YAML, YAML_ADDED),
    ] {
        let dir = folder((name, old));
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(heard(&mut ann).await, said(["Ok(true)"; 3]), "{name}");
        becomes(&dir, name, new).await;
        becomes(&dir, "kits.json", JSON_ADDED).await;
        becomes(&dir, "kits.yml", YAML_ADDED).await;
        assert!(!dir.path.join("test.add-settings/config.toml").exists());

        let (mut bob, _) = join(&instance, "Bob").await;
        assert_eq!(heard(&mut bob).await, said(["Ok(false)"; 3]), "{name}");
        instance.shutdown().await;
        assert_eq!(text(&dir, name), new);
    }
}

#[tokio::test]
async fn a_replay_adds_the_same_keys() {
    let dir = folder(("config.yaml", YAML));
    let path = std::env::temp_dir().join(format!(
        "orewyn-test-{}-settings-add.orewynrpl",
        std::process::id()
    ));
    let extra = format!(
        "{TWO_WORLDS}\n[replay]\nrecord = true\nfull-outputs = true\npath = {:?}\n",
        path.display().to_string()
    );
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(heard(&mut ann).await, said(["Ok(true)"; 3]));
    becomes(&dir, "kits.yml", YAML_ADDED).await;
    instance.shutdown().await;

    // The replay starts from the files of the start and writes none.
    let files = [
        ("config.yaml", YAML),
        ("kits.json", JSON),
        ("kits.yml", YAML),
    ];
    for (name, old) in files {
        std::fs::write(dir.path.join("test.add-settings").join(name), old).unwrap();
    }
    let file = read(&std::fs::read(&path).unwrap()).unwrap();
    let outcome = run(&plugins::config(&dir, &extra), &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(text(&dir, "kits.yml"), YAML);
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_full_folder_takes_no_key() {
    // Eight bytes short of the folder's 8 MiB, so no new line fits.
    let room = 8 * 1024 * 1024 - 8 - JSON.len() - "# \nsize: 1\n".len() - "{}".len();
    let filler = format!("# {}\nsize: 1\n", "x".repeat(room));
    let dir = only("test:add-settings")
        .file("test:add-settings", "config.json", "{}")
        .file("test:add-settings", "kits.json", JSON)
        .file("test:add-settings", "kits.yml", &filler);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = heard(&mut ann).await;
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(
        got.iter()
            .all(|m| matches!(m, Seen::Message(m) if m.contains("the folder is full"))),
        "{got:?}"
    );
    assert_eq!(text(&dir, "kits.json"), JSON);
    instance.shutdown().await;
}
