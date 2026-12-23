//! Temporary worlds from templates: what clients see in each copy.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::flat::{Flat, flat, registry};
use common::plugins;
use common::templates::make_template;
use common::worlds::join;
use orewyn::{Instance, WorldProviders};
use orewyn_satchel::schematic::Schematic;
use orewyn_testclient::{Seen, TestClient};

/// Where the plugin saves the copy, relative to the crate folder.
const SAVED: &str = "target/test-templates/saved";

fn other() -> Arc<Flat> {
    let f = flat();
    Arc::new(Flat {
        bedrock: f.stone,
        stone: f.bedrock,
        glowstone: f.glowstone,
    })
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                folders.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(p).unwrap());
            }
        }
    }
    out
}

fn config(dir: &plugins::Dir, template: &Path, more: &str) -> orewyn_config::Config {
    let extra = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         [templates]\n{more}\n\
         [templates.\"test:arena\"]\nstorage = \"vanilla:anvil\"\npath = '{}'\n\
         preload = true\n",
        template.display()
    );
    plugins::config(dir, &extra)
}

async fn start(template: &Path, more: &str) -> anyhow::Result<(Instance, plugins::Dir)> {
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\", \"test:*\"]")
        .settings("test:templates", &format!("save-to = {SAVED:?}"));
    let config = config(&dir, template, more);
    let providers = WorldProviders::default().generator("test:other", other());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers).await?;
    Ok((instance, dir))
}

/// Reads until the client sees `state` at `at`, or fails.
async fn expect(client: &mut TestClient, at: [i32; 3], state: &str) {
    let want = registry().state_id(state, &[]);
    let [x, y, z] = at;
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while client.block_at(x, y, z) != want {
        assert!(
            tokio::time::Instant::now() < until,
            "{at:?} is {:?}, not {state}: {:#?}",
            client.block_at(x, y, z),
            common::logs::lines()
        );
        let _ = client.next_seen(Duration::from_millis(100)).await.unwrap();
    }
}

async fn expect_message(client: &mut TestClient, part: &str) {
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        match client.next_seen(Duration::from_millis(500)).await.unwrap() {
            Some(Seen::Message(m)) if m.contains(part) => return,
            _ => assert!(
                tokio::time::Instant::now() < until,
                "no message with {part}"
            ),
        }
    }
}

#[tokio::test]
async fn copies_of_a_template_change_reset_and_save_alone() {
    common::logs::capture();
    let _ = std::fs::remove_dir_all(SAVED);
    let tmp = tempfile::tempdir().unwrap();
    let template = tmp.path().join("arena");
    make_template(&template).await;
    let before = files(&template);
    let (instance, _dir) = start(&template, "").await.unwrap();

    let (mut ann, _) = join(&instance, "Ann").await;
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    expect(&mut ann, [1, 10, 1], "minecraft:stone").await;

    let (mut bob, _) = join(&instance, "Bob").await;
    expect(&mut bob, [1, 10, 1], "minecraft:stone").await;
    assert_eq!(
        bob.block_at(1, 70, 1),
        registry().state_id("minecraft:air", &[])
    );

    // The third player makes the plugin reset the first copy.
    let (_cat, _) = join(&instance, "Cat").await;
    expect_message(&mut ann, "reset test:a").await;
    expect(&mut ann, [1, 70, 1], "minecraft:air").await;

    // The fourth writes in the first copy again and saves it.
    let (_dan, _) = join(&instance, "Dan").await;
    expect(&mut ann, [2, 70, 2], "minecraft:gold_block").await;
    let (mut eve, _) = join(&instance, "Eve").await;
    expect(&mut eve, [2, 70, 2], "minecraft:gold_block").await;
    expect(&mut eve, [1, 10, 1], "minecraft:stone").await;

    // Outside the template: the generator's chunks, or nothing.
    let (mut fay, _) = join(&instance, "Fay").await;
    expect(&mut fay, [80, 10, 0], "minecraft:bedrock").await;
    let (mut gil, _) = join(&instance, "Gil").await;
    expect(&mut gil, [80, 10, 0], "minecraft:air").await;

    let (mut hal, _) = join(&instance, "Hal").await;
    expect_message(&mut hal, "no template `test:missing`").await;

    instance.shutdown().await;
    assert_eq!(files(&template), before, "the template was written");
    std::fs::remove_dir_all("target/test-templates").unwrap();
}

#[tokio::test]
async fn a_plugin_writes_stored_chunks_and_exports_them() {
    common::logs::capture();
    let out = "target/test-templates-export";
    let _ = std::fs::remove_dir_all(out);
    let tmp = tempfile::tempdir().unwrap();
    let lobby = tmp.path().join("lobby");
    make_template(&lobby).await;
    let dir = plugins::package_of("orewyn_test_templates")
        .set("test:templates", "worlds = [\"orewyn:lobby\"]")
        .settings("test:templates", &format!("export-to = {out:?}"));
    let worlds = format!(
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         storage = \"vanilla:anvil\"\npath = '{}'\n",
        lobby.display()
    );
    let config = plugins::config(&dir, &worlds);
    let providers = WorldProviders::default();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;

    let file = Path::new(out).join("spawn.schem");
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while !file.exists() {
        assert!(
            tokio::time::Instant::now() < until,
            "no export: {:#?}",
            common::logs::lines()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let schematic = Schematic::read(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(schematic.block(1, 0, 1), Some("minecraft:gold_block"));
    assert_eq!(schematic.block(0, 0, 0), Some("minecraft:air"));

    instance.shutdown().await;
    std::fs::remove_dir_all(out).unwrap();
}

#[tokio::test]
async fn a_template_over_the_limit_or_missing_stops_the_start() {
    let tmp = tempfile::tempdir().unwrap();
    let template = tmp.path().join("arena");
    make_template(&template).await;
    let why = start(&template, "max-chunks = 10")
        .await
        .err()
        .unwrap()
        .to_string();
    assert!(why.contains("over the limit of 10"), "{why}");
    let why = start(&tmp.path().join("nothing"), "")
        .await
        .err()
        .unwrap()
        .to_string();
    assert!(why.contains("test:arena"), "{why}");
}
