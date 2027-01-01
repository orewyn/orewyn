//! The sounds and block effects of what players do, at vanilla's range (issues 408 and 477).

use crate::common;

use common::building::{HOTBAR, dig, joined, passes, place, registry_id, state, state_of, world};
use common::movement::PATIENCE;
use common::scene;
use common::worlds::{messages_until, nothing_for, seen, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, PlayerActionKind, SoundSource,
};
use orewyn::tools::testclient::{Seen, TestClient};

const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];
const AT: (i32, i32, i32) = (2, 63, 0);
const MIDDLE: (f64, f64, f64) = (2.5, 63.5, 0.5);

pub fn sound(name: &str, at: (f64, f64, f64), volume: f32, pitch: f32) -> Seen {
    let id = registry_id("sound_event", name);
    Seen::Sound(id, at, volume, pitch, SoundSource::Block)
}

/// Checks that the pitch of each sound is in vanilla's random range and sets it to the lowest,
/// so that the rest compares exactly.
pub fn varied(mut got: Vec<Seen>, low: f32, high: f32) -> Vec<Seen> {
    for seen in &mut got {
        if let Seen::Sound(.., pitch, _) = seen {
            assert!((low..=high).contains(pitch), "pitch {pitch}");
            *pitch = low;
        }
    }
    got
}

fn broke(pos: (i32, i32, i32), block: Option<u32>) -> Seen {
    let data = i32::try_from(block.unwrap()).unwrap();
    Seen::LevelEvent(2001, pos, data, false)
}

fn effect(s: &Seen) -> bool {
    matches!(
        s,
        Seen::Sound(..) | Seen::LevelEvent(..) | Seen::BlockEvent(..)
    )
}

/// Only the sounds, level events and block events of what a client saw.
pub async fn heard(client: &mut TestClient) -> Vec<Seen> {
    let mut got = seen(client, 500).await;
    got.retain(effect);
    got
}

/// The sounds and block effects that a client gets until `done` holds for them.
async fn hears(client: &mut TestClient, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| {
        let got = c.seen_for(time).await;
        got.map(|got| got.into_iter().filter(effect).collect::<Vec<_>>())
    };
    until(client, read, done).await
}

/// The next `count` sounds and block effects of a client, with none after them.
async fn next_heard(client: &mut TestClient, count: usize) -> Vec<Seen> {
    let got = hears(client, |got| got.len() >= count).await;
    silent(client).await;
    got
}

async fn silent(client: &mut TestClient) {
    nothing_for(client, 500, effect).await;
}

/// Ann acts, Bob stands beside them and Carl 30 blocks away.
async fn three(instance: &Instance) -> [TestClient; 3] {
    let ann = joined(instance, "Ann").await;
    let bob = joined(instance, "Bob").await;
    let carl = joined(instance, "Carl").await;
    scene::teleport(instance, "Carl", [32.5, 63.0, 0.5]);
    [ann, bob, carl]
}

async fn click(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client.select_slot(8).await.unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

pub async fn start_three() -> (Instance, [TestClient; 3]) {
    // No random tick: an aged cactus is another block state than the one a test names.
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    scene::gamerule(&instance, "random_tick_speed", 0);
    let mut players = three(&instance).await;
    // Carl has moved away, and what each was told before is read.
    scene::tell(&instance, "@a", "ready");
    for p in &mut players {
        let said = messages_until(p, "ready", PATIENCE).await;
        assert_eq!(said.last().map(String::as_str), Some("ready"));
    }
    (instance, players)
}

#[tokio::test]
async fn others_hear_a_block_placed_and_broken_and_the_builder_does_not() {
    let (instance, [mut ann, mut bob, mut carl]) = start_three().await;
    place(&mut ann, "stone", FLOOR, 1).await;
    assert_eq!(
        next_heard(&mut bob, 1).await,
        [sound("block.stone.place", MIDDLE, 1.0, 0.8)]
    );
    // A sound of volume 1 carries 16 blocks.
    silent(&mut carl).await;
    silent(&mut ann).await;

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, PLACED, 2).await;
    // A level event carries 64 blocks.
    for other in [&mut bob, &mut carl] {
        assert_eq!(next_heard(other, 1).await, [broke(AT, state("stone"))]);
    }
    silent(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn others_hear_a_door_open_close_and_break() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "oak_door", FLOOR, 1).await;
    next_heard(&mut bob, 1).await;
    let door = |name: &str| sound(name, MIDDLE, 1.0, 0.9);
    let mut pitches = Vec::new();
    let turns = ["open", "close", "open", "close"];
    for (sequence, turn) in (2..).zip(turns) {
        click(&mut ann, PLACED, sequence).await;
        let got = next_heard(&mut bob, 1).await;
        pitches.extend(got.iter().filter_map(|s| match s {
            Seen::Sound(.., pitch, _) => Some(pitch.to_bits()),
            _ => None,
        }));
        let name = format!("block.wooden_door.{turn}");
        assert_eq!(varied(got, 0.9, 1.0), [door(&name)]);
    }
    pitches.dedup();
    assert!(pitches.len() > 1, "the pitch is random: {pitches:?}");
    silent(&mut ann).await;

    ann.set_creative_slot(HOTBAR, -1).await.unwrap();
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, PLACED, 6).await;
    let got = next_heard(&mut bob, 2).await;
    assert_eq!(got.len(), 2, "both halves: {got:?}");
    silent(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_and_hear_a_chest_lid() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "chest", FLOOR, 1).await;
    next_heard(&mut bob, 1).await;
    let chest = registry_id("block", "chest");
    let lid = |viewers, name| {
        [
            Seen::BlockEvent(AT, 1, viewers, chest),
            sound(name, MIDDLE, 0.5, 0.9),
        ]
    };
    click(&mut ann, PLACED, 2).await;
    assert_eq!(
        varied(next_heard(&mut bob, 2).await, 0.9, 1.0),
        lid(1, "block.chest.open")
    );
    // Leaving closes the screen.
    drop(ann);
    assert_eq!(
        varied(next_heard(&mut bob, 2).await, 0.9, 1.0),
        lid(0, "block.chest.close")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn fire_lava_and_unsupported_blocks_are_heard() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "flint_and_steel", FLOOR, 1).await;
    assert_eq!(
        varied(next_heard(&mut bob, 1).await, 0.8, 1.2),
        [sound("item.flintandsteel.use", MIDDLE, 1.0, 0.8)]
    );

    scene::block(&instance, [5, 63, 3], "torch");
    passes(&mut bob, [5, 63, 3], "torch").await;
    scene::block(&instance, [5, 62, 3], "air");
    let got = next_heard(&mut bob, 1).await;
    assert_eq!(got, [broke((5, 63, 3), state_of("torch"))]);

    scene::block(&instance, [4, 63, 5], "lava");
    scene::block(&instance, [5, 63, 5], "water");
    let fizz = Seen::LevelEvent(1501, (4, 63, 5), 0, false);
    let got = hears(&mut bob, |got| got.contains(&fizz)).await;
    assert!(got.contains(&fizz), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_large_chest_moves_both_lids_with_one_sound() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "chest", FLOOR, 1).await;
    place(&mut ann, "chest", [3, 62, 0], 2).await;
    next_heard(&mut bob, 2).await;
    click(&mut ann, PLACED, 3).await;
    let got = varied(next_heard(&mut bob, 3).await, 0.9, 1.0);
    let lids = got.iter().filter(|s| matches!(s, Seen::BlockEvent(..)));
    assert_eq!(lids.count(), 2, "{got:?}");
    let between = sound("block.chest.open", (3.0, 63.5, 0.5), 0.5, 0.9);
    assert!(got.contains(&between), "{got:?}");
    assert_eq!(got.len(), 3, "{got:?}");
    instance.shutdown().await;
}
