//! A creative operator changes block states with the debug stick.

use crate::common;

use common::building::{dig, joined, passes, place, seen_until_ack, start, world};
use common::lists::Lists;
use common::worlds::stays;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Seen, TestClient};

const AT: [i32; 3] = [1, 63, 2];

/// Left-clicks the stairs and returns what the action bar then says.
async fn select(client: &mut TestClient, sequence: i32) -> Vec<String> {
    let stage = PlayerActionKind::StartDestroyBlock;
    dig(client, stage, AT, sequence).await;
    bar(&seen_until_ack(client, sequence).await)
}

/// Right-clicks the stairs with the stick in hand and returns what the action bar then says.
async fn cycle(client: &mut TestClient, sequence: i32) -> Vec<String> {
    client
        .use_item_on(AT, BlockFace::Up, sequence)
        .await
        .unwrap();
    bar(&seen_until_ack(client, sequence).await)
}

fn bar(seen: &[Seen]) -> Vec<String> {
    let text = |s: &Seen| match s {
        Seen::ActionBar(t) => Some(t.clone()),
        _ => None,
    };
    seen.iter().filter_map(text).collect()
}

fn said(what: &str, property: &str, value: &str) -> Vec<String> {
    vec![format!(
        "item.minecraft.debug_stick.{what}({property},{value})"
    )]
}

#[tokio::test]
async fn an_operator_selects_and_cycles_block_states_with_the_debug_stick() {
    // Ann is an operator of level 4, Bob is not one.
    let lists = Lists::new("debug-stick");
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("setblock 1 63 2 oak_stairs");
    passes(&mut ann, AT, "oak_stairs").await;
    passes(&mut bob, AT, "oak_stairs").await;

    // Bob changes nothing with either click.
    place(&mut bob, "debug_stick", AT, 1).await;
    assert!(bar(&seen_until_ack(&mut bob, 1).await).is_empty());
    assert!(select(&mut bob, 2).await.is_empty());
    let stairs = common::building::state("oak_stairs");
    stays(&mut ann, 300, |c| c.block_at(1, 63, 2) == stairs).await;

    // Without a choice, a right click changes the first property.
    place(&mut ann, "debug_stick", AT, 1).await;
    let got = bar(&seen_until_ack(&mut ann, 1).await);
    assert_eq!(got, said("update", "facing", "south"));
    passes(&mut ann, AT, "oak_stairs[facing=south]").await;

    // A left click selects the properties one after another and breaks nothing.
    assert_eq!(select(&mut ann, 2).await, said("select", "facing", "south"));
    assert_eq!(select(&mut ann, 3).await, said("select", "half", "bottom"));
    assert_eq!(cycle(&mut ann, 4).await, said("update", "half", "top"));
    passes(&mut ann, AT, "oak_stairs[facing=south,half=top]").await;
    passes(&mut bob, AT, "oak_stairs[facing=south,half=top]").await;

    // Sneaking goes backwards.
    ann.sneak(true).await.unwrap();
    assert_eq!(select(&mut ann, 5).await, said("select", "facing", "south"));
    assert_eq!(cycle(&mut ann, 6).await, said("update", "facing", "north"));
    passes(&mut ann, AT, "oak_stairs[half=top]").await;

    // A block without properties says so.
    let stone = [1, 62, 2];
    let stage = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann, stage, stone, 7).await;
    let got = bar(&seen_until_ack(&mut ann, 7).await);
    assert_eq!(got, ["item.minecraft.debug_stick.empty(minecraft:stone)"]);
    stays(&mut ann, 300, |c| {
        c.block_at(1, 62, 2) == common::building::state("stone")
    })
    .await;
    instance.shutdown().await;
}
