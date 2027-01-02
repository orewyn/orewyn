//! A player builds a circuit and a client sees it work, with `vanilla:redstone` on and off.

mod contacts;
mod ore;

use crate::common;
use crate::common::clock;
use crate::common::clock::InGame;

use std::time::Duration;

use crate::common::scene::start;
use crate::sounds::{heard, sound, varied};
use common::building::{
    dig, handled, inventory, joined, place, registry_id, settles as becomes, state_of, world,
};
use common::movement::PATIENCE;
use common::worlds::{seen_until, stays, watch};
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Other, Seen, TestClient};

const LEVER: [i32; 3] = [1, 63, 2];
const DUST: [i32; 3] = [2, 63, 2];
const REPEATER: [i32; 3] = [3, 63, 2];
const LAMP: [i32; 3] = [4, 63, 2];

/// A lever, dust, a repeater and a lamp in a row from west to east, placed by hand.
async fn build(client: &mut TestClient) {
    for (sequence, (item, [x, y, z])) in (1..).zip([
        ("lever", LEVER),
        ("redstone", DUST),
        ("redstone_lamp", LAMP),
    ]) {
        place(client, item, [x, y - 1, z], sequence).await;
    }
    handled(client).await;
}

async fn click(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_lever_powers_dust_a_repeater_and_a_lamp() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    build(&mut ann).await;
    // The repeater's output is its east side: it faces the west, where its input is.
    instance.command("setblock 3 63 2 repeater[facing=west]");
    becomes(&mut ann, DUST, "redstone_wire[east=side,west=side]").await;

    click(&mut ann, LEVER, 10).await;
    becomes(
        &mut ann,
        DUST,
        "redstone_wire[east=side,west=side,power=15]",
    )
    .await;
    becomes(&mut ann, REPEATER, "repeater[facing=west,powered=true]").await;
    becomes(&mut ann, LAMP, "redstone_lamp[lit=true]").await;

    // A click on the repeater sets the next delay.
    click(&mut ann, REPEATER, 11).await;
    becomes(
        &mut ann,
        REPEATER,
        "repeater[facing=west,delay=2,powered=true]",
    )
    .await;

    click(&mut ann, LEVER, 12).await;
    becomes(&mut ann, LAMP, "redstone_lamp").await;
    becomes(&mut ann, DUST, "redstone_wire[east=side,west=side]").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_the_plugin_redstone_does_nothing() {
    let config = format!(
        "{}[plugins]\n\"vanilla:redstone\" = false\n",
        world("creative", 0.5, None)
    );
    // The scene plugin would need a `[plugins]` table of its own.
    let instance = common::building::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 4 63 2 redstone_lamp");
    instance.command("setblock 3 63 2 redstone_block");
    becomes(&mut ann, [3, 63, 2], "redstone_block").await;
    let unlit = |c: &TestClient| {
        let [x, y, z] = LAMP;
        c.block_at(x, y, z) == state_of("redstone_lamp")
    };
    stays(&mut ann, 500, unlit).await;
    instance.shutdown().await;
}

const PISTON: [i32; 3] = [3, 63, 2];
const SWITCH: [i32; 3] = [2, 63, 2];
const FRONT: [i32; 3] = [4, 63, 2];
const BEYOND: [i32; 3] = [5, 63, 2];

/// A second player sees a sticky piston push a stone and pull it back, and gets the block
/// events that move the arm on its client and the two sounds.
#[tokio::test]
async fn others_see_and_hear_a_piston_extend_and_retract() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    place(&mut ann, "lever", [2, 62, 2], 1).await;
    instance.command("setblock 3 63 2 sticky_piston[facing=east]");
    instance.command("setblock 4 63 2 stone");
    becomes(&mut bob, FRONT, "stone").await;
    let _ = heard(&mut bob).await;

    let turns = [
        (
            0,
            "block.piston.extend",
            0.85,
            "piston_head[facing=east,type=sticky]",
            "stone",
        ),
        (1, "block.piston.contract", 0.75, "stone", "air"),
    ];
    for (sequence, (event, name, high, front, beyond)) in (2..).zip(turns) {
        click(&mut ann, SWITCH, sequence).await;
        // The block event and the sound come first, then the blocks arrive.
        let block = registry_id("block", "sticky_piston");
        let moved = Seen::BlockEvent((PISTON[0], PISTON[1], PISTON[2]), event, 5, block);
        let id = registry_id("sound_event", name);
        let mut got = seen_until(&mut bob, |_, got| {
            let sounded = got
                .iter()
                .any(|s| matches!(s, Seen::Sound(heard, ..) if *heard == id));
            sounded && got.contains(&moved)
        })
        .await;
        got.retain(|s| matches!(s, Seen::Sound(..) | Seen::BlockEvent(..)));
        // The lever's own click is not of the piston.
        got.retain(|s| !matches!(s, Seen::Sound(_, at, ..) if (at.0 - 3.5).abs() > f64::EPSILON));
        let got = varied(got, 0.6, high);
        becomes(&mut bob, FRONT, front).await;
        becomes(&mut bob, BEYOND, beyond).await;
        assert!(got.contains(&moved), "{got:?}");
        assert!(
            got.contains(&sound(name, (3.5, 63.5, 2.5), 0.5, 0.6)),
            "{got:?}"
        );
    }
    instance.shutdown().await;
}

/// Where the client last saw the item that was dropped since `known` was found.
/// Watches it for two seconds, the time it takes to come to rest, and again
/// until `there` holds for where it lies.
pub(crate) async fn item_at(
    client: &mut TestClient,
    known: &mut Option<(i32, f64)>,
    there: impl Fn(f64) -> bool,
) -> f64 {
    let deadline = clock::now() + PATIENCE;
    loop {
        for other in client.others_in(Duration::from_secs(2)).await.unwrap() {
            match other {
                Other::Spawned {
                    id, position, kind, ..
                } if kind == registry_id("entity_type", "item") => {
                    *known = Some((id, position.0));
                }
                Other::Moved { id, position, .. } if known.is_some_and(|k| k.0 == id) => {
                    *known = Some((id, position.0));
                }
                _ => {}
            }
        }
        let found = known.is_some_and(|k| there(k.1));
        if found || clock::now() >= deadline {
            return known.expect("an item").1;
        }
    }
}

/// An item that lies in front of a piston is carried on by it.
#[tokio::test]
async fn a_piston_pushes_a_loose_item() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Ann drops a diamond at their feet and steps away.
    ann.move_to(4.5, 63.0, 2.5).await.unwrap();
    ann.look(0.0, 90.0).await.unwrap();
    instance.command("give Ann diamond 1");
    let diamond = common::building::item("diamond");
    seen_until(&mut ann, |_, got| {
        inventory(got).is_some_and(|s| s.total(diamond) > 0)
    })
    .await;
    dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    ann.move_to(10.5, 63.0, 2.5).await.unwrap();
    let mut item = None;
    let in_front = |x| (4.0..5.0).contains(&x);
    let before = item_at(&mut ann, &mut item, in_front).await;
    assert!(in_front(before), "the item lies at {before}");

    instance.command("setblock 3 63 2 piston[facing=east]");
    instance.command("setblock 2 63 2 redstone_block");
    let pushed = |x| x >= 5.0;
    let after = item_at(&mut ann, &mut item, pushed).await;
    assert!(pushed(after), "the item was left at {after}");
    instance.shutdown().await;
}

/// A creative player who breaks the head of an extended piston takes the base with it.
#[tokio::test]
async fn breaking_a_piston_head_in_creative_removes_the_base() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 3 63 2 piston[facing=east]");
    instance.command("setblock 2 63 2 redstone_block");
    becomes(&mut ann, FRONT, "piston_head[facing=east]").await;
    ann.others_in(Duration::from_millis(200)).await.unwrap();

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, FRONT, 1).await;
    becomes(&mut ann, PISTON, "air").await;
    becomes(&mut ann, FRONT, "air").await;
    let dropped = registry_id("entity_type", "item");
    // A drop would have been sent before a cow that is summoned now.
    let later = watch(&instance, &mut ann, |_| true).await;
    assert!(
        !later
            .iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == dropped)),
        "{later:?}"
    );
    instance.shutdown().await;
}
