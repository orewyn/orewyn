//! A save that fails and a nearly full disk reach the operators, the metrics and the stop.

use crate::common::clock::count_ticks;
use orewyn::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType};

use crate::common::building::{plain, providers};
use crate::common::lists::Lists;
use crate::common::worlds::{join, nothing_for, seen};

/// A storage that stores nothing, and refuses writes or runs out of space when told to.
pub(crate) struct Broken {
    pub(crate) refuses: AtomicBool,
    pub(crate) space: AtomicU64,
}

impl OldChunks for Broken {}

impl WorldStorage for Broken {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        Ok(WorldMeta {
            seed: None,
            spawn: None,
            spawn_rotation: [0.0; 2],
        })
    }

    fn load(&self, _: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        Ok(vec![None; chunks.len()])
    }

    fn save(&self, _: &str, _: &[Chunk]) -> Result<(), String> {
        if self.refuses.load(Ordering::Relaxed) {
            Err("no space left on device".into())
        } else {
            Ok(())
        }
    }

    fn usable_space(&self, _: &str) -> Option<u64> {
        Some(self.space.load(Ordering::Relaxed))
    }

    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

fn worlds(lists: &Lists) -> String {
    format!(
        "{}[worlds]\nview-distance = 2\nsave-interval = 5\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         storage = \"test:broken\"\npath = \"/tmp/orewyn-unused-{}\"\nspawn = [0.5, 63.0, 0.5]\n",
        lists.toml(),
        std::process::id()
    )
}

async fn start(lists: &Lists, refuses: bool, space: u64) -> Instance {
    let config = plain(&worlds(lists));
    let (instance, _) = start_on(&config, refuses, space).await;
    instance
}

async fn start_on(config: &Config, refuses: bool, space: u64) -> (Instance, Arc<Broken>) {
    let broken = Arc::new(Broken {
        refuses: AtomicBool::new(refuses),
        space: AtomicU64::new(space),
    });
    let providers = providers("stone").storage("test:broken", Arc::<Broken>::clone(&broken));
    let instance = Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    (instance, broken)
}

/// Whether the client is warned within a few seconds.
async fn warned(client: &mut TestClient) -> bool {
    for _ in 0..20 {
        if seen(client, 500).await.contains(&Seen::LowDiskSpace) {
            return true;
        }
    }
    false
}

const PLENTY: u64 = 1 << 40;

#[tokio::test]
async fn failing_saves_warn_operators_are_counted_and_are_reported_at_the_stop() {
    let lists = Lists::new("save-fails");
    let instance = start(&lists, true, PLENTY).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut ann, _) = join(&instance, "Ann").await;

    assert!(warned(&mut ann).await, "the operator was not warned");
    nothing_for(&mut bob, 500, |s| *s == Seen::LowDiskSpace).await;
    let stats = instance.kernel_stats();
    assert!(stats.saves().failures() > 0);
    assert_eq!(stats.saves().usable_space(), Some(PLENTY));

    instance.shutdown().await;
    let unsaved = stats.saves().unsaved();
    assert!(
        unsaved
            .iter()
            .any(|u| u.ends_with("chunks of world orewyn:world")),
        "{unsaved:?}"
    );
}

#[tokio::test]
async fn a_nearly_full_disk_warns_operators_and_a_good_stop_reports_nothing() {
    let lists = Lists::new("disk-full");
    let instance = start(&lists, false, 1024).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    assert!(warned(&mut ann).await, "the operator was not warned");

    let stats = instance.kernel_stats();
    instance.shutdown().await;
    assert_eq!(stats.saves().failures(), 0);
    assert_eq!(stats.saves().unsaved(), Vec::<String>::new());
}

#[tokio::test]
async fn a_plugin_decides_who_is_warned() {
    let lists = Lists::new("warned-by-permission");
    let packages =
        crate::common::packages::packages_of(&["orewyn_test_permits", "orewyn_test_clients"]);
    let dir = crate::common::clients::only_in(packages, "test:commands");
    let config = crate::common::plugins::config(&dir, &worlds(&lists));
    let (instance, broken) = start_on(&config, false, PLENTY).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;

    instance.command("permit Bob orewyn:notify.warnings");
    instance.command("forbid Ann orewyn:notify.warnings");
    seen(&mut ann, 500).await;
    broken.space.store(1024, Ordering::Relaxed);

    assert!(warned(&mut bob).await, "the player was not warned");
    nothing_for(&mut ann, 500, |s| *s == Seen::LowDiskSpace).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn save_all_reports_what_the_storage_refused() {
    let lists = Lists::new("save-all-fails");
    let config = plain(&format!(
        "{}{}",
        worlds(&lists),
        crate::common::rcon::CONFIG
    ));
    let (instance, _) = start_on(&config, true, PLENTY).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // Chunks are made, and a periodic save of them has failed.
    assert!(warned(&mut ann).await, "the operator was not warned");

    let mut rcon = crate::common::rcon::logged_in(&instance).await;
    let said = rcon.run("save-all").await;

    assert_eq!(
        said,
        "Saving the game (this may take a moment!)\n\
         Unable to save the game (is there enough disk space?)"
    );
    instance.shutdown().await;
}
