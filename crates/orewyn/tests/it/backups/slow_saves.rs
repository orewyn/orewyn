//! A backup and a full save on a storage that takes no write until the test lets it: the
//! ticks go on meanwhile ([ADR-3943]). It holds the writes and times no tick, which a busy
//! machine makes late now and then.

use crate::common::clock;
use crate::common::clock::{count_ticks, ticks_pass};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType};

use crate::backups::{folder, waits_for};
use crate::common::building::{plain, providers};
use crate::common::lists::Lists;
use crate::common::logs;
use crate::common::worlds::join;

/// Writes nothing until it is released, and counts the chunks that it has written.
#[derive(Default)]
struct Slow {
    released: AtomicBool,
    written: AtomicUsize,
}

/// Releases the storage when it goes out of scope, so that a test that fails does not leave
/// a thread waiting for it.
struct Release(Arc<Slow>);

impl Drop for Release {
    fn drop(&mut self) {
        self.0.released.store(true, Ordering::Relaxed);
    }
}

impl OldChunks for Slow {}

impl WorldStorage for Slow {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        Ok(WorldMeta::default())
    }

    fn load(&self, _: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        Ok(vec![None; chunks.len()])
    }

    fn save(&self, _: &str, chunks: &[Chunk]) -> Result<(), String> {
        while !self.released.load(Ordering::Relaxed) {
            clock::blocking::sleep(Duration::from_millis(1));
        }
        self.written.fetch_add(chunks.len(), Ordering::Relaxed);
        Ok(())
    }

    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_and_a_full_save_during_it_do_not_stop_the_ticks() {
    let dir = tempfile::tempdir().unwrap();
    let lists = Lists::new("slow-saves");
    // A world that a backup copies, so that the backup has something to do.
    let kept = dir.path().join("kept");
    std::fs::create_dir(&kept).unwrap();
    let config = plain(&format!(
        "{}{}[worlds]\ndefault = \"orewyn:world\"\nview-distance = 18\nsave-interval = 1000000\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nstorage = \"test:slow\"\npath = {:?}\n\
         spawn = [0.5, 63.0, 0.5]\n[worlds.\"orewyn:kept\"]\nstorage = \"vanilla:anvil\"\n\
         path = {:?}\n",
        lists.toml(),
        folder(dir.path()),
        dir.path().join("slow").display().to_string(),
        kept.display().to_string(),
    ));
    let slow = Arc::new(Slow::default());
    let providers = providers("stone").storage("test:slow", Arc::<Slow>::clone(&slow));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (_ann, _) = join(&instance, "Ann").await;
    settled(&instance).await;
    assert_eq!(slow.written.load(Ordering::Relaxed), 0);

    let release = Release(Arc::clone(&slow));
    let from = logs::lines().len();
    instance.command("backup");
    // It starts at the end of its tick.
    ticks_pass(&instance, 3).await;
    instance.command("save-all");
    waits_for(from, "Saving the game").await;
    // A tick that waits for a write would wait here for good.
    ticks_pass(&instance, 20).await;
    assert!(!logs::has_line_since(from, &["Made the backup "]));
    assert!(!logs::has_line_since(from, &["Saved the game"]));

    drop(release);
    waits_for(from, "Made the backup ").await;
    waits_for(from, "Saved the game").await;
    let written = slow.written.load(Ordering::Relaxed);
    assert!(written >= 1000, "only {written} chunks changed");
    instance.shutdown().await;
}

/// Waits until the chunks of the player are made: no tick is late for two seconds.
async fn settled(instance: &Instance) {
    let stats = instance.kernel_stats();
    let from = stats.ticks();
    let mut seen = logs::lines().len();
    for _ in 0..60 {
        clock::sleep(Duration::from_secs(2)).await;
        if stats.ticks() > from + 100 && !logs::has_line_since(seen, &["a tick took longer"]) {
            return;
        }
        seen = logs::lines().len();
    }
    panic!("the ticks stayed late");
}
