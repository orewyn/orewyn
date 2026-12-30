//! `host:blocks`: a plugin sets the biomes of a box. The client that holds the chunk sees them,
//! and the world keeps them.

use crate::common;
use crate::common::clock;
use crate::common::clock::count_ticks;

use common::clients::only;
use common::plugins;
use common::worlds::{join, seen, seen_until};
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Seen, TestClient};
use std::time::Duration;

async fn start(config: &Config) -> Instance {
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Reads until the client holds the block that the test changes, or half a minute passes.
async fn until(client: &mut TestClient, done: impl Fn(&TestClient) -> bool) -> Vec<Seen> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !done(client) {
        assert!(clock::now() < deadline, "not in time: {got:?}");
        got.extend(seen(client, 100).await);
    }
    got
}

#[tokio::test]
async fn a_plugin_sets_the_biomes_of_a_box_and_they_are_saved() {
    let dir = only("test:blocks");
    let saved = tempfile::tempdir().unwrap();
    let worlds = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        saved.path().display()
    );
    let config = plugins::config(&dir, &worlds);

    let instance = start(&config).await;
    let (mut client, _) = join(&instance, "Ann").await;
    until(&mut client, |c| c.biome_at(5, 62, 5).is_some()).await;
    let before = client.biome_at(5, 62, 5);
    client.command("desert").await.unwrap();
    let answer = "desert: unknown true, over the limit true";
    let answered = |s: &Seen| matches!(s, Seen::Message(m) if m == answer);
    let got = seen_until(&mut client, |c, got| {
        c.biome_at(5, 62, 5) != before && got.iter().any(answered)
    })
    .await;
    let desert = client.biome_at(5, 62, 5);
    // The corners of the box, then the first block past each side.
    for at in [[4, 56, 4], [7, 63, 7]] {
        assert_eq!(client.biome_at(at[0], at[1], at[2]), desert, "{at:?}");
    }
    for at in [[3, 62, 5], [8, 62, 5], [5, 64, 5], [5, 55, 5], [5, 62, 8]] {
        assert_eq!(client.biome_at(at[0], at[1], at[2]), before, "{at:?}");
    }
    assert!(got.iter().any(answered), "{got:?}");
    instance.shutdown().await;

    let instance = start(&config).await;
    let (mut client, _) = join(&instance, "Ann").await;
    until(&mut client, |c| c.biome_at(5, 62, 5).is_some()).await;
    assert_eq!(client.biome_at(5, 62, 5), desert);
    assert_eq!(client.biome_at(8, 62, 5), before);
    instance.shutdown().await;
}
