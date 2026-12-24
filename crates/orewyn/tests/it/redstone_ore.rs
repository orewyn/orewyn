//! Redstone ore, as a second player sees a touch light it and a random tick put it out.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use crate::common::building::{dig, joined, start, state_of, world};
use crate::common::worlds::seen;

/// In the ground, a step from where players join.
const ORE: [i32; 3] = [3, 62, 0];
const DARK: &str = "redstone_ore";
const LIT: &str = "redstone_ore[lit=true]";
/// The hotbar slot that stays empty.
const EMPTY: i16 = 8;

async fn becomes(client: &mut TestClient, want: &str) {
    let [x, y, z] = ORE;
    let want = state_of(want);
    for _ in 0..100 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_eq!(client.block_at(x, y, z), want);
}

/// Ann acts and Bob watches the ore.
async fn two(mode: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.select_slot(EMPTY).await.unwrap();
    instance.command("gamerule random_tick_speed 0");
    instance.command("setblock 3 62 0 redstone_ore");
    becomes(&mut bob, DARK).await;
    (instance, ann, bob)
}

/// Puts the ore out by random ticks, then stops them again.
async fn goes_out(instance: &Instance, bob: &mut TestClient) {
    instance.command("gamerule random_tick_speed 4096");
    becomes(bob, DARK).await;
    instance.command("gamerule random_tick_speed 0");
}

#[tokio::test]
async fn others_see_redstone_ore_light_when_hit_used_or_stepped_on() {
    let (instance, mut ann, mut bob) = two("survival").await;

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, ORE, 1).await;
    becomes(&mut bob, LIT).await;
    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, ORE, 2).await;
    goes_out(&instance, &mut bob).await;

    ann.use_item_on(ORE, BlockFace::Up, 3).await.unwrap();
    becomes(&mut bob, LIT).await;
    goes_out(&instance, &mut bob).await;

    // A sneaking player walks over it without a trace.
    ann.sneak(true).await.unwrap();
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    seen(&mut bob, 500).await;
    assert_eq!(bob.block_at(ORE[0], ORE[1], ORE[2]), state_of(DARK));
    ann.sneak(false).await.unwrap();
    ann.move_to(3.4, 63.0, 0.5).await.unwrap();
    becomes(&mut bob, LIT).await;
    instance.shutdown().await;
}
