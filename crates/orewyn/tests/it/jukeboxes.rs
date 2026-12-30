//! Jukeboxes by hand: a disc goes in with a use, comes out with the next, and drops with the
//! block.

use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{dig, item, joined, start, state_of, world};
use crate::common::inventory::Player;
use crate::common::setups::caught_up;
use crate::common::worlds::until;
use crate::statistics::Screen;

const JUKEBOX: [i32; 3] = [1, 63, 1];
const PLAY: i32 = 1010;
const STOP: i32 = 1011;

/// How many discs Ann carries.
fn discs(ann: &Player) -> i32 {
    let disc = item("music_disc_11");
    let held = ann.own.slots.iter().filter(|s| s.1.item == disc);
    held.map(|s| s.1.count).sum()
}

/// Whether the jukebox shows a disc.
fn holds_a_disc(ann: &Player) -> bool {
    let [x, y, z] = JUKEBOX;
    let state = ann.client.block_at(x, y, z);
    assert!(
        state == state_of("jukebox") || state == state_of("jukebox[has_record=true]"),
        "{state:?}"
    );
    state == state_of("jukebox[has_record=true]")
}

/// Whether the block of the jukebox is `name`.
fn shows(ann: &Player, name: &str) -> bool {
    let [x, y, z] = JUKEBOX;
    ann.client.block_at(x, y, z) == state_of(name)
}

/// Waits until `other` hears the jukebox start or stop a song.
async fn hears(other: &mut Player, event: i32) {
    let at = (JUKEBOX[0], JUKEBOX[1], JUKEBOX[2]);
    let is = |s: &Seen| matches!(s, Seen::LevelEvent(e, pos, ..) if *e == event && *pos == at);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut other.client, read, |got| got.iter().any(is)).await;
    assert!(got.iter().any(is), "{got:?}");
}

#[tokio::test]
async fn a_disc_goes_into_a_jukebox_by_hand_and_comes_out_again() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    // A disc hops off the top of the jukebox. On ground as high as that top, it stays within
    // reach of the middle; from the jukebox down to lower ground it can slide past it.
    instance.command("fill 0 63 0 2 63 2 stone");
    instance.command("setblock 1 63 1 jukebox");
    // Bob only listens: out of reach of the discs that drop.
    instance.command("tp Bob 5.5 64.0 5.5");
    instance.command("gamemode creative Ann");
    instance.command("give Ann music_disc_11");
    ann.until(|ann| shows(ann, "jukebox") && discs(ann) == 1)
        .await;

    // Creative keeps the disc in the hand.
    ann.use_on(JUKEBOX).await;
    hears(&mut bob, PLAY).await;
    ann.until(|ann| shows(ann, "jukebox[has_record=true]"))
        .await;
    ann.stays(200, |ann| discs(ann) == 1).await;
    assert!(holds_a_disc(&ann));
    assert_eq!(discs(&ann), 1, "{:?}", ann.own);
    // The next use takes the disc out, whatever the hand holds.
    ann.use_on(JUKEBOX).await;
    hears(&mut bob, STOP).await;
    ann.until(|ann| shows(ann, "jukebox")).await;
    assert!(!holds_a_disc(&ann));

    // Ann picks up the disc that popped out, and loses both. Ann stands where a player reaches a
    // disc on top of the jukebox and one in the hole that a broken jukebox leaves.
    instance.command("tp Ann 1.5 63.4 1.5");
    ann.until(|ann| discs(ann) == 2).await;
    instance.command("clear Ann");
    ann.until(|ann| discs(ann) == 0).await;
    instance.command("tp Ann 0.5 64.0 0.5");

    // Survival takes the disc out of the hand.
    instance.command("gamemode survival Ann");
    instance.command("give Ann music_disc_11");
    ann.until(|ann| discs(ann) == 1).await;
    ann.use_on(JUKEBOX).await;
    hears(&mut bob, PLAY).await;
    ann.until(|ann| shows(ann, "jukebox[has_record=true]") && discs(ann) == 0)
        .await;
    assert!(holds_a_disc(&ann));
    assert_eq!(discs(&ann), 0, "{:?}", ann.own);
    ann.use_on(JUKEBOX).await;
    hears(&mut bob, STOP).await;
    instance.command("tp Ann 1.5 63.4 1.5");
    ann.until(|ann| discs(ann) == 1).await;
    assert_eq!(discs(&ann), 1, "{:?}", ann.own);
    let stats = Screen::ask(&mut ann.client).await;
    assert_eq!(stats.custom("play_record"), Some(2));

    // Broken, it falls silent and drops what it held.
    instance.command("tp Ann 0.5 64.0 0.5");
    caught_up(&instance, &mut ann, "Ann").await;
    ann.use_on(JUKEBOX).await;
    hears(&mut bob, PLAY).await;
    ann.until(|ann| discs(ann) == 0).await;
    assert_eq!(discs(&ann), 0, "{:?}", ann.own);
    instance.command("gamemode creative Ann");
    caught_up(&instance, &mut ann, "Ann").await;
    let started = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, started, JUKEBOX, 90).await;
    hears(&mut bob, STOP).await;
    instance.command("gamemode survival Ann");
    instance.command("tp Ann 1.5 63.4 1.5");
    ann.until(|ann| discs(ann) == 1).await;
    assert_eq!(discs(&ann), 1, "{:?}", ann.own);
    instance.shutdown().await;
}
