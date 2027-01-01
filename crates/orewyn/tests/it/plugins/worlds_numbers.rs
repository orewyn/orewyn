//! Two worlds number what they spawn alone, and never give one UUID twice.

use crate::common;

use common::building::registry_id;
use common::movement::PATIENCE;
use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, join, next_seen, respawn, until};
use orewyn::tools::testclient::{Other, TestClient};
use uuid::Uuid;

/// The type and UUID of each drop, snowball and bolt that appears, until there are three.
async fn spawned(client: &mut TestClient) -> Vec<(i32, Uuid)> {
    let kinds = ["item", "snowball", "lightning_bolt"].map(|k| registry_id("entity_type", k));
    let read = async |c: &mut TestClient, wait| {
        let others = c.others_for(wait).await?;
        others.iter().for_each(|o| eprintln!("OTHER {o:?}"));
        Ok(others
            .into_iter()
            .filter_map(|o| match o {
                Other::Spawned { kind, uuid, .. } if kinds.contains(&kind) => Some((kind, uuid)),
                _ => None,
            })
            .collect())
    };
    let mut got = until(client, read, |got| got.len() >= kinds.len()).await;
    got.sort_unstable();
    got
}

#[tokio::test]
async fn two_worlds_that_spawn_in_one_tick_count_alone_and_share_no_uuid() {
    // The entity plugin spawns; the other one moves Bob, the second to join, to the arena.
    let mover = stage(&[(
        "orewyn_test_worlds",
        &[world("test:world-mover2-arena", "")],
    )]);
    let dir = plugins::package_of("orewyn_test_entities")
        .approve("test:world-mover2-arena", plugins::WORLD_PERMS);
    for file in std::fs::read_dir(&mover.path).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), dir.path.join(file.file_name())).unwrap();
    }
    // Things spawn only where a chunk is loaded, so the worlds have a generator. Bob is not
    // read while Ann is.
    let toml = TWO_WORLDS
        .replace("timeout-ms = 4000", "timeout-ms = 60000")
        .replace("spawn = ", "generator = \"orewyn:flat\"\nspawn = ");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let moved = respawn("orewyn:arena", (0.5, 100.0, 0.5));
    while next_seen(&mut bob).await != moved {}
    for client in [&mut ann, &mut bob] {
        assert!(client.wait_for_chunks(9, PATIENCE).await.unwrap());
    }

    instance.command("made twice");

    let lobby = spawned(&mut ann).await;
    let arena = spawned(&mut bob).await;
    assert_eq!((lobby.len(), arena.len()), (3, 3), "{lobby:?} {arena:?}");
    for ((kind, here), (other, there)) in lobby.iter().zip(&arena) {
        assert_eq!(kind, other);
        assert_ne!(here, there);
        // The number of the thing in its world, which the other world does not raise.
        assert_eq!((here.as_u64_pair().1, there.as_u64_pair().1), (1, 1));
    }
    instance.shutdown().await;
}
