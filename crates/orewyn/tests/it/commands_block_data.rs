//! The `{...}` data of `setblock` and `fill`: a client sees what the block entities hold
//! (milestone 0.2.4).

use crate::common;

use common::answers::answered;
use common::building::{assert_blocks, joined, start, state, world};
use common::inventory::{Player, some};
use common::lists::Lists;
use common::worlds::message;
use orewyn::tools::testclient::{Seen, TestClient};

const CHEST: &str = r#"chest{Items:[{Slot:0b,id:"minecraft:diamond",count:3}]}"#;

/// A flat world with Ann as an operator, whose lists are not those of other tests.
async fn operator_world(name: &str) -> (Lists, orewyn::instance::Instance, Player) {
    let lists = Lists::new(name);
    let config = format!("{}{}", lists.toml(), world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // Past what the join sends.
    answered(&mut ann.client, "no-such-command").await;
    (lists, instance, ann)
}

/// Runs a command as the player and returns what the instance says.
async fn run(ann: &mut Player, command: &str) -> Vec<Seen> {
    let mut got = answered(&mut ann.client, command).await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    got
}

/// The front text of the sign that the client was told of.
fn text_of(ann: &Player, at: [i32; 3]) -> String {
    text_of_front(&ann.client, at)
}

/// The same, as any client sees it.
fn text_of_front(client: &TestClient, [x, y, z]: [i32; 3]) -> String {
    let Some((_, Some(data))) = client.block_entity_at(x, y, z) else {
        panic!("no sign data at {x} {y} {z}");
    };
    format!("{data:?}")
}

#[tokio::test]
async fn setblock_and_fill_write_the_data_of_block_entities() {
    let (_lists, instance, mut ann) = operator_world("block-data").await;
    let place = format!("setblock 2 63 0 {CHEST}");
    assert_eq!(
        run(&mut ann, &place).await,
        [message("Changed the block at 2, 63, 0")]
    );
    // The same block with the same data changes nothing.
    assert_eq!(
        run(&mut ann, &place).await,
        [message("Could not set the block")]
    );
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([2, 63, 0]).await;
    ann.until_shows(&[(0, some("diamond", 3))]).await;
    ann.close().await;

    run(
        &mut ann,
        r#"fill 4 63 4 6 63 4 oak_sign{front_text:{messages:["Hello there","","",""]}}"#,
    )
    .await;
    let written = |p: &Player, x| {
        let sign = p.client.block_entity_at(x, 63, 4);
        format!("{sign:?}").contains("Hello there")
    };
    ann.until(|p| (4..=6).all(|x| written(p, x))).await;
    for x in 4..=6 {
        assert!(text_of(&ann, [x, 63, 4]).contains("Hello there"));
    }
    // A filter with data takes only the blocks that hold it.
    run(
        &mut ann,
        r#"setblock 5 63 4 oak_sign{front_text:{messages:["Other","","",""]}}"#,
    )
    .await;
    let said = run(
        &mut ann,
        r#"fill 4 63 4 6 63 4 stone replace oak_sign{front_text:{messages:["Other"]}}"#,
    )
    .await;
    assert_eq!(said, [message("Successfully filled 1 block(s)")]);
    ann.until(|p| p.client.block_at(5, 63, 4) == state("stone"))
        .await;
    assert_blocks(
        &ann.client,
        &[
            ([5, 63, 4], state("stone")),
            ([4, 63, 4], state("oak_sign")),
        ],
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn data_over_a_limit_changes_nothing() {
    let (_lists, instance, mut ann) = operator_world("block-data-limits").await;
    let deep = format!("chest{{a:{}{}}}", "[".repeat(600), "]".repeat(600));
    let said = run(&mut ann, &format!("setblock 2 63 0 {deep}")).await;
    assert_eq!(
        said,
        [message(
            "Tried to read NBT tag with too high complexity, depth > 512"
        )]
    );
    // 32 768 chests of 2 KiB each are over what one `fill` writes.
    let big = format!("chest{{CustomName:\"{}\"}}", "a".repeat(2000));
    let said = run(&mut ann, &format!("fill 0 63 0 31 94 31 {big}")).await;
    let said = format!("{said:?}");
    assert!(said.contains("Too much block data"), "{said}");
    let air = |p: &Player| p.client.block_at(2, 63, 0) == state("air");
    ann.until(air).await;
    ann.stays(600, air).await;
    assert_blocks(&ann.client, &[([2, 63, 0], state("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_has_its_block_entity_from_the_moment_it_is_set() {
    let (_lists, instance, mut ann) = operator_world("block-born").await;
    run(&mut ann, "setblock 2 63 0 chest").await;
    run(&mut ann, "setblock 3 63 0 oak_sign").await;
    let said = run(
        &mut ann,
        "fill 2 63 0 2 63 0 barrel replace chest{Items:[]}",
    )
    .await;
    assert_eq!(said, [message("Successfully filled 1 block(s)")]);
    // A player who joins is told of them with the chunk.
    let bob = joined(&instance, "Bob").await;
    assert!(bob.block_entity_at(2, 63, 0).is_some(), "the barrel");
    assert!(text_of_front(&bob, [3, 63, 0]).contains("messages"));
}
