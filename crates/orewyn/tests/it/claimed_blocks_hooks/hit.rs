//! A player's hit of a claimed block reaches its plugin
//! ([ADR-4087](../../../../../docs/adr/ADR-4087-plugins-hear-hits-on-claimed-blocks.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Seen, TestClient};

use super::{AT, claiming, logged, set};
use crate::common::building::{dig, joined, passes, registry_id, world};
use crate::common::logs;
use crate::common::plugins::{self, Dir};
use crate::common::scene;
use crate::common::setups::started;
use crate::common::worlds::{nothing_for, seen_until};

const HIT: PlayerActionKind = PlayerActionKind::StartDestroyBlock;

/// [`super::start_in`] with `vanilla:redstone` off.
async fn start(mode: &str, block: &str) -> (Dir, Instance, TestClient) {
    logs::capture();
    let dir = claiming(block, "\"hit\"");
    let extra = format!("{}[tick]\nrandom-tick-speed = 0\n", world(mode, 0.5, None));
    let off = "[plugins]\n\"vanilla:redstone\" = false\n";
    let text = plugins::config_text(&dir, &extra).replace("[plugins]\n", off);
    let instance = started(plugins::parsed(&text)).await;
    let mut client = joined(&instance, "Ann").await;
    scene::teleport(&instance, "Ann", [2.5, 63.0, 1.5]);
    set(&instance, [AT[0], AT[1] - 1, AT[2]], "grass_block");
    set(&instance, AT, block);
    passes(&mut client, AT, block).await;
    (dir, instance, client)
}

fn note(s: &Seen) -> bool {
    matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:block.note_block.harp")
}

fn hits() -> usize {
    let lines = logs::lines();
    lines
        .iter()
        .filter(|l| l.contains("crops felt a hit"))
        .count()
}

#[tokio::test]
async fn a_hit_on_a_claimed_note_block_is_heard_once_and_counted() {
    let (_dir, instance, mut ann) = start("survival", "note_block").await;
    dig(&mut ann, HIT, AT, 1).await;
    seen_until(&mut ann, |_, got| got.iter().any(note)).await;
    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, AT, 2).await;
    nothing_for(&mut ann, 500, note).await;
    assert_eq!(hits(), 1, "{:#?}", logs::lines());

    // Only the plugin counted it.
    let stat = registry_id("custom_stat", "play_noteblock");
    ann.request_statistics().await.unwrap();
    let got = seen_until(&mut ann, |_, got| {
        got.iter().any(|s| matches!(s, Seen::Statistics(_)))
    })
    .await;
    let counted = got.iter().find_map(|s| match s {
        Seen::Statistics(stats) => stats.iter().find(|(_, id, _)| *id == stat),
        _ => None,
    });
    assert_eq!(counted.map(|s| s.2), Some(1), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_creative_player_does_not_hit_a_claimed_block() {
    let (_dir, instance, mut ann) = start("creative", "note_block").await;
    dig(&mut ann, HIT, AT, 1).await;
    passes(&mut ann, AT, "air").await;
    nothing_for(&mut ann, 500, note).await;
    assert_eq!(hits(), 0, "{:#?}", logs::lines());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_that_breaks_at_once_comes_before_the_break() {
    let (_dir, instance, mut ann) = start("survival", "torch").await;
    dig(&mut ann, HIT, AT, 1).await;
    logged(&mut ann, "crops felt a hit of Ann, on air: false").await;
    passes(&mut ann, AT, "air").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_that_its_plugin_takes_away_when_hit_drops_nothing() {
    let (_dir, instance, mut ann) = start("survival", "dandelion").await;
    dig(&mut ann, HIT, AT, 1).await;
    passes(&mut ann, AT, "air").await;
    let dropped = |s: &Seen| matches!(s, Seen::Dropped(_));
    nothing_for(&mut ann, 500, dropped).await;
    instance.shutdown().await;
}
