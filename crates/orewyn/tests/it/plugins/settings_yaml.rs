//! `config.yml` and `config.yaml`: a plugin reads YAML settings as it reads
//! TOML ones, hears of edits, and is told where a file is refused.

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

async fn refused(dir: Dir) -> String {
    let Err(error) = plugins::try_start(&dir, TWO_WORLDS, Vec::new()).await else {
        panic!("the instance started")
    };
    error.to_string()
}

#[tokio::test]
async fn yaml_defaults_are_read_and_an_edit_reaches_the_plugin_without_a_restart() {
    let dir = only("test:yaml-settings");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    hears_all(&mut ann, &said("joined Some(\"0.5\") sky@5 sword@1")).await;
    let folder = dir.path.join("test.yaml-settings");
    assert!(folder.join("config.yml").is_file());

    let edit = "max-speed: 0.9\narena:\n  names: [pit, cave]\n";
    write(&dir, "test.yaml-settings/config.yml", edit);
    hears_all(&mut ann, &said("config.yml Some(\"0.9\") cave@3 sword@1")).await;

    // The settings stay; the other file of the same look says that it changed.
    write(&dir, "test.yaml-settings/config.yml", "max-speed: [");
    write(
        &dir,
        "test.yaml-settings/kits/pvp.yaml",
        "items:\n  - bow\n",
    );
    hears_all(&mut ann, &said("kits/pvp.yaml Some(\"0.9\") cave@3 bow@2")).await;

    // The other spelling of the extension is read the same way.
    std::fs::remove_file(folder.join("config.yml")).unwrap();
    let other = "# mine\nmax-speed: 2\narena:\n  names:\n    - a\n    - hall\n";
    write(&dir, "test.yaml-settings/config.yaml", other);
    let ends =
        |s: &Seen| matches!(s, Seen::Message(last) if last.ends_with("Some(\"2\") hall@6 bow@2"));
    let changed = seen_until(&mut ann, |got| got.last().is_some_and(ends)).await;
    nothing_for(&mut ann, 800, |_| true).await;
    let Some(Seen::Message(last)) = changed.last() else {
        panic!("{changed:?}")
    };
    assert!(last.ends_with("Some(\"2\") hall@6 bow@2"), "{last}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_admins_yaml_file_replaces_a_toml_default() {
    let dir = only("test:settings").file("test:settings", "config.yaml", "max-speed: 0.7\n");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    hears_all(&mut ann, &said("Some(0.7) None [max-speed]")).await;
    assert!(!dir.path.join("test.settings/config.toml").exists());
    instance.shutdown().await;
}

#[tokio::test]
async fn more_than_one_settings_file_stops_the_start_and_each_is_named() {
    let names = ["config.toml", "config.json", "config.yml", "config.yaml"];
    for pair in [&names[..], &names[2..]] {
        let mut dir = only("test:settings");
        for name in pair {
            dir = dir.file("test:settings", name, "{}");
        }
        let error = refused(dir).await;
        assert!(pair.iter().all(|name| error.contains(name)), "{error}");
    }
}

/// A start says where a file is wrong and why, and never what the line holds.
#[tokio::test]
async fn a_yaml_file_that_is_not_taken_stops_the_start_by_file_line_and_column() {
    let deep = format!("a: {}", "[".repeat(100_000));
    let expands = "a: &a [hunter22]\nb: [*a, *a]\n";
    for (text, at) in [
        ("a: 1\npassword: hunter22: c\n", "line 2, column "),
        ("pvp: off\n", "line 1, column 6"),
        ("password: !!str hunter22\n", "line 1, column "),
        (expands, "line 1, column "),
        ("a: 1\n---\na: hunter22\n", "line 2, column 1"),
        (deep.as_str(), "nested too deeply"),
    ] {
        let dir = only("test:settings").file("test:settings", "config.yml", text);
        let error = refused(dir).await;
        assert!(error.contains("config.yml"), "{error}");
        assert!(error.contains(at), "{error}");
        assert!(!error.contains("hunter22"), "{error}");
    }
}
