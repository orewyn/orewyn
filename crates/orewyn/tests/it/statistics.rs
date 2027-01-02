//! The statistics that the player files hold are sent when the statistics screen asks, and
//! kept. Orewyn counts none: plugins do, through `host:progress`.

use crate::common::beds::died;
use crate::common::building::{joined, registry_id, start, world};
use crate::common::worlds::seen;
use crate::death::fight_in;
use orewyn::tools::testclient::{Seen, TestClient};
use std::path::Path;

/// What the screen shows, as the IDs of the type and the key, and the value.
async fn screen(client: &mut TestClient) -> Vec<(i32, i32, i32)> {
    client.request_statistics().await.unwrap();
    for _ in 0..50 {
        for event in seen(client, 100).await {
            if let Seen::Statistics(stats) = event {
                return stats;
            }
        }
    }
    panic!("no statistics arrived");
}

/// Gives the one player saved in `folder` the counters `custom`.
fn save(folder: &Path, custom: &str) {
    let player = std::fs::read_dir(folder.join("players/data")).unwrap();
    let player = player.map(|file| file.unwrap().path());
    let player = player
        .into_iter()
        .find(|file| file.extension().is_some_and(|x| x == "dat"))
        .expect("the player is saved");
    let stats = folder.join("players/stats");
    std::fs::create_dir_all(&stats).unwrap();
    let file = stats
        .join(player.file_stem().unwrap())
        .with_extension("json");
    let saved = format!(r#"{{"stats":{{"minecraft:custom":{custom}}},"DataVersion":4000}}"#);
    std::fs::write(file, saved).unwrap();
}

#[tokio::test]
async fn saved_statistics_show_on_the_screen_and_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;

    save(&folder, r#"{"minecraft:jump":3}"#);

    let jump = (
        registry_id("stat_type", "custom"),
        registry_id("custom_stat", "jump"),
        3,
    );
    for _ in 0..2 {
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        assert_eq!(screen(&mut ann).await, [jump]);
        drop(ann);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_death_leaves_the_time_since_rest_to_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    drop(joined(&instance, "Bob").await);
    instance.shutdown().await;
    save(
        &folder,
        r#"{"minecraft:time_since_rest":7,"minecraft:time_since_death":9}"#,
    );

    let mut f = fight_in(&config, &[]).await;
    let got = f.kill(died).await;
    assert!(died(&got), "{got:?}");
    // The screen answers the living.
    f.bob.respawn().await.unwrap();
    let custom = registry_id("stat_type", "custom");
    let keys = ["time_since_rest", "time_since_death"];
    let [rest, death] = keys.map(|key| registry_id("custom_stat", key));
    let mut kept = screen(&mut f.bob).await;
    kept.retain(|&(_, key, _)| key == rest || key == death);
    kept.sort_unstable();
    let mut want = [(custom, rest, 7), (custom, death, 9)];
    want.sort_unstable();
    assert_eq!(kept, want);
    f.instance.shutdown().await;
}
