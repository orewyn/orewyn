//! Temporary worlds from templates: what clients see in each copy.

mod waiting;

use crate::common;
use crate::common::clock::count_ticks;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::flat::registry;
use common::plugins;
use common::templates::{
    ANVIL, Format, POLAR, SLIME, expect, make_template, make_template_seen, other,
};
use common::worlds::{files, join};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::schematic::Schematic;

fn config(
    dir: &plugins::Dir,
    format: Format,
    template: &Path,
    more: &str,
) -> orewyn::config::Config {
    let extra = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         [templates]\n{more}\n\
         [templates.\"test:arena\"]\nstorage = \"{}\"\npath = '{}'\n\
         preload = true\n",
        format.storage,
        template.display()
    );
    plugins::config(dir, &extra)
}

async fn start(
    format: Format,
    template: &Path,
    saved: &str,
    more: &str,
) -> anyhow::Result<(Instance, plugins::Dir)> {
    let dir = plugins::package_of("orewyn_test_templates")
        .settings("test:templates", &format!("save-to = {saved:?}"));
    let config = config(&dir, format, template, more);
    let providers = WorldProviders::default().generator("test:other", other());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)?;
    Ok((instance, dir))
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

/// `out` is where the plugin saves the copy, relative to the crate folder: a plugin may only
/// write a relative path.
async fn change_reset_and_save(format: Format, out: &str) {
    common::logs::capture();
    let _ = std::fs::remove_dir_all(out);
    let saved = format!("{out}/{}", format.name);
    let tmp = tempfile::tempdir().unwrap();
    let template = tmp.path().join(format.name);
    make_template(format, &template).await;
    let before = files(&template);
    let (instance, _dir) = start(format, &template, &saved, "").await.unwrap();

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
    // The copy was saved in the format of the template that it came from.
    assert_eq!(Path::new(&saved).is_file(), template.is_file());
    std::fs::remove_dir_all(out).unwrap();
}

#[tokio::test]
async fn copies_of_a_template_change_reset_and_save_alone() {
    Box::pin(change_reset_and_save(ANVIL, "exports/test-templates")).await;
}

#[tokio::test]
async fn copies_of_a_polar_template_change_reset_and_save_alone() {
    Box::pin(change_reset_and_save(POLAR, "exports/test-templates-polar")).await;
}

#[tokio::test]
async fn copies_of_a_slime_template_change_reset_and_save_alone() {
    Box::pin(change_reset_and_save(SLIME, "exports/test-templates-slime")).await;
}

#[tokio::test]
async fn a_plugin_writes_stored_chunks_and_exports_them() {
    let out = "exports/test-templates-export";
    let schematic = export_stored_write(out, 2, "").await;
    assert_eq!(schematic.block(1, 0, 1), Some("minecraft:gold_block"));
    assert_eq!(schematic.block(0, 0, 0), Some("minecraft:air"));
}

/// The chunk at x 80 is stored and outside what the player sees, so storage has still to read
/// it when the plugin asks for the export.
#[tokio::test]
async fn an_export_holds_a_write_to_a_chunk_that_is_still_being_read() {
    let out = "exports/test-templates-export-unread";
    let far = ", export-at = \"81 70 1\", export-box = \"80 70 0 81 70 1\"";
    let schematic = export_stored_write(out, 6, far).await;
    assert_eq!(schematic.block(1, 0, 1), Some("minecraft:gold_block"));
}

/// The export of the plugin that writes a stored block as the first player joins, in a lobby
/// stored as far as `stored` chunks from its spawn point.
async fn export_stored_write(out: &str, stored: u32, more: &str) -> Schematic {
    common::logs::capture();
    let _ = std::fs::remove_dir_all(out);
    let tmp = tempfile::tempdir().unwrap();
    let lobby = tmp.path().join("lobby");
    make_template_seen(ANVIL, &lobby, stored).await;
    let dir = plugins::package_of("orewyn_test_templates")
        .settings("test:templates", &format!("export-to = {out:?}{more}"));
    let worlds = format!(
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         storage = \"vanilla:anvil\"\npath = '{}'\n",
        lobby.display()
    );
    let config = plugins::config(&dir, &worlds);
    let providers = WorldProviders::default();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (_ann, _) = join(&instance, "Ann").await;

    let schematic = exported(&Path::new(out).join("spawn.schem")).await;
    instance.shutdown().await;
    std::fs::remove_dir_all(out).unwrap();
    schematic
}

/// The schematic at `file`, once the instance has written it.
async fn exported(file: &Path) -> Schematic {
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    while !file.exists() {
        assert!(
            tokio::time::Instant::now() < until,
            "no export: {:#?}",
            common::logs::lines()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Schematic::read(&std::fs::read(file).unwrap()).unwrap()
}

#[tokio::test]
async fn a_template_over_the_limit_or_missing_stops_the_start() {
    let tmp = tempfile::tempdir().unwrap();
    for format in [ANVIL, POLAR] {
        let template = tmp.path().join(format.name);
        make_template(format, &template).await;
        let refused = |path: PathBuf, more: &'static str| async move {
            let started = start(format, &path, "unused", more).await;
            started.err().unwrap().to_string()
        };
        let why = refused(template.clone(), "max-chunks = 10").await;
        assert!(why.contains("over the limit of 10"), "{why}");
        let why = refused(tmp.path().join("nothing"), "").await;
        assert!(why.contains("test:arena"), "{why}");
    }
}

/// An export into the plugin folder would be read as a package at the next start.
#[tokio::test]
async fn an_export_outside_the_exports_folder_is_refused_and_the_instance_restarts() {
    common::logs::capture();
    // Both relative to the crate folder, as a default `plugins.dir` is.
    let root = "target/test-export-refused";
    let _ = std::fs::remove_dir_all(root);
    let plugins_dir = Path::new(root).join("plugins");
    let target = plugins_dir.join("z.wasm");
    let tmp = tempfile::tempdir().unwrap();
    let lobby = tmp.path().join("lobby");
    make_template(ANVIL, &lobby).await;
    let mut dir = plugins::package_of("orewyn_test_templates");
    std::fs::create_dir_all(&plugins_dir).unwrap();
    for entry in std::fs::read_dir(&dir.path).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), plugins_dir.join(entry.file_name())).unwrap();
    }
    dir.path = plugins_dir.clone();
    let export = format!("export-to = \"\", export-file = {:?}", target.display());
    let dir = dir.settings("test:templates", &export);
    let worlds = format!(
        "[worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n\
         storage = \"vanilla:anvil\"\npath = '{}'\n",
        lobby.display()
    );
    let config = plugins::config(&dir, &worlds);
    let providers = WorldProviders::default();
    let start = || Instance::start_full(&config, Vec::new(), None, &providers);
    let instance = start().await.inspect(count_ticks).unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    // The plugin tells the player why, or else the file appears.
    expect_message(&mut ann, "is not a path inside `exports/`").await;
    instance.shutdown().await;
    assert!(!target.exists());
    start().await.unwrap().shutdown().await;
    std::fs::remove_dir_all(root).unwrap();
}
