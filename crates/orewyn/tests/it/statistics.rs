//! The statistics that the player files hold are sent when the statistics screen asks, and
//! kept. Orewyn counts none: plugins do, through `host:progress`.

use crate::common::building::{joined, registry_id, start, world};
use crate::common::worlds::seen;
use orewyn::tools::testclient::{Seen, TestClient};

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

#[tokio::test]
async fn saved_statistics_show_on_the_screen_and_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;

    let player = std::fs::read_dir(folder.join("players/data")).unwrap();
    let player = player.map(|file| file.unwrap().path());
    let player = player
        .into_iter()
        .find(|file| file.extension().is_some_and(|x| x == "dat"))
        .expect("Ann is saved");
    let stats = folder.join("players/stats");
    std::fs::create_dir_all(&stats).unwrap();
    let file = stats
        .join(player.file_stem().unwrap())
        .with_extension("json");
    let jumps = r#"{"stats":{"minecraft:custom":{"minecraft:jump":3}},"DataVersion":4000}"#;
    std::fs::write(file, jumps).unwrap();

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
