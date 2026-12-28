//! A world with a link to a folder outside it: a save would write there.

#![cfg(unix)]

use crate::common;
use crate::common::clock::count_ticks;
use crate::save_failures::Broken;

use std::os::unix::fs::symlink;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};

use common::building::{joined, plain, providers, start, world};
use orewyn::config::Config;
use orewyn::instance::Instance;

#[tokio::test]
async fn a_linked_folder_stops_the_start_until_the_admin_allows_its_target() {
    let dir = tempfile::tempdir().unwrap();
    let (folder, outside) = (dir.path().join("world"), dir.path().join("outside"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    symlink(&outside, folder.join("data")).unwrap();
    let text = world("creative", 0.5, Some(&folder));
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let base = "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\n";
    let flat = text.replace("test:flat", "orewyn:flat");
    let config = Config::from_toml(&format!("{base}data-dir = {data:?}\n{flat}")).unwrap();

    let error = format!(
        "{:#}",
        Instance::start(&config)
            .await
            .inspect(count_ticks)
            .err()
            .unwrap()
    );
    assert!(error.contains("worlds.allowed-links"), "{error}");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

    let allowed = format!("[worlds]\nallowed-links = [{outside:?}]\n");
    let instance = start(&text.replace("[worlds]\n", &allowed), "stone").await;
    let ann = joined(&instance, "Ann").await;
    drop(ann);
    instance.shutdown().await;
    assert!(std::fs::read_dir(&outside).unwrap().count() > 0);
}

#[tokio::test]
async fn a_world_of_a_plugins_storage_is_checked_since_state_is_saved_into_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (folder, outside) = (dir.path().join("world"), dir.path().join("outside"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    symlink(&outside, folder.join("data")).unwrap();
    let text = world("creative", 0.5, None);
    let config = plain(&format!(
        "{text}storage = \"test:broken\"\npath = {folder:?}\n"
    ));
    let storage = Arc::new(Broken {
        refuses: AtomicBool::new(false),
        space: AtomicU64::new(1 << 40),
    });
    let providers = providers("stone").storage("test:broken", storage);

    let started = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks);
    let error = format!("{:#}", started.err().unwrap());
    assert!(error.contains("worlds.allowed-links"), "{error}");
}
