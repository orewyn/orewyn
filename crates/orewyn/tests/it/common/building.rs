//! Setup of the tests that break and place blocks: a flat world and a creative hotbar.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn::vanilla::worldgen::features::StateRegistry;

use super::flat::{Flat, registry};
use super::logs;
pub use super::setups::{
    give_ann, hold_in_survival, inventory, mob_world, rejoined, settles, standing, start_plugins,
    with_mobs,
};
use super::worlds::{join, seen, seen_until};

/// The first hotbar slot of the inventory.
pub const HOTBAR: i16 = 36;

/// A config without plugins, with `extra` appended.
pub fn plain(extra: &str) -> Config {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{extra}"
    );
    clock::fast(Config::from_toml(&text).expect("test config"))
}

/// The ID of an item in the registry of the data generator.
pub fn item(name: &str) -> i32 {
    registry_id("item", name)
}

/// The ID of an entry of a vanilla registry, such as `stone` in `item`.
pub fn registry_id(registry: &str, name: &str) -> i32 {
    let path = super::vanilla::dir().join("reports/registries.json");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let entries = &report[format!("minecraft:{registry}")]["entries"];
    let id = &entries[format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

/// The default state of a block.
pub fn state(name: &str) -> Option<u32> {
    registry().state_id(&format!("minecraft:{name}"), &[])
}

/// A state with properties, such as `oak_door[half=upper]`; the others have their defaults.
///
/// The registry is read once: a test generator calls this for each block that it places, and
/// reading the block report takes seconds in an unoptimised build, on a chunk thread that
/// gets little of a busy machine.
pub fn state_of(text: &str) -> Option<u32> {
    static STATES: LazyLock<StateRegistry> =
        LazyLock::new(|| StateRegistry::load(&super::vanilla::dir()).unwrap());
    STATES.parse(&format!("minecraft:{text}"))
}

/// Stone, or `ground`, up to y = 62.
pub fn providers(ground: &str) -> WorldProviders {
    let flat = Arc::new(Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state(ground).unwrap(),
        glowstone: 0,
    });
    WorldProviders::default().generator("test:flat", flat)
}

pub fn world(mode: &str, spawn: f64, storage: Option<&Path>) -> String {
    let storage = storage.map_or_else(String::new, |p| {
        format!("storage = \"vanilla:anvil\"\npath = {:?}\n", p.display())
    });
    format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"{mode}\"\n\
         generator = \"test:flat\"\nspawn = [{spawn}, 63.0, 0.5]\n{storage}"
    )
}

pub async fn start(extra: &str, ground: &str) -> Instance {
    let config = plain(extra);
    Instance::start_full(&config, Vec::new(), None, &providers(ground))
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Starts a world where nothing changes by itself: no random tick ages copper or dries
/// farmland between a click and the look at its block.
pub async fn start_still(mode: &str) -> Instance {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    instance.command("gamerule random_tick_speed 0");
    instance
}

pub async fn joined(instance: &Instance, name: &str) -> TestClient {
    let (mut client, _) = join(instance, name).await;
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", logs::lines());
    client
}

/// The highest sequence number that the instance acknowledged in the next `ms` milliseconds.
pub async fn acked(client: &mut TestClient, ms: u64) -> Option<i32> {
    highest_ack(&seen(client, ms).await)
}

fn highest_ack(seen: &[Seen]) -> Option<i32> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::BlockAck(n) => Some(*n),
            _ => None,
        })
        .max()
}

/// The highest sequence number acknowledged once the instance acknowledged `sequence`.
pub async fn ack_of(client: &mut TestClient, sequence: i32) -> Option<i32> {
    highest_ack(&seen_until_ack(client, sequence).await)
}

/// What the client sees until the instance acknowledges `sequence`. That tick can take long:
/// the first use of a loot table reads them all. The 300 ms more for what the same tick shows
/// promise nothing: a caller that asserts anything but the acknowledgement waits for it, as
/// with [`passes`] or [`seen_until`](super::answers::seen_until).
pub async fn seen_until_ack(client: &mut TestClient, sequence: i32) -> Vec<Seen> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !got
        .iter()
        .any(|s| matches!(s, Seen::BlockAck(n) if *n >= sequence))
    {
        assert!(clock::now() < deadline, "{got:?} {:#?}", logs::lines());
        got.extend(seen(client, 100).await);
    }
    got.extend(seen(client, 300).await);
    got
}

/// Waits until the client's own inventory holds `name` in `slot`, as after a `give`.
pub async fn until_holds(client: &mut TestClient, slot: i16, name: &str) {
    let (slot, item) = (usize::try_from(slot).unwrap(), item(name));
    let there = |s: &Seen| {
        matches!(s, Seen::Screen(s)
            if s.window == 0 && s.at(slot).is_some_and(|held| held.item == item))
    };
    let got = super::answers::seen_until(client, |got| got.iter().any(there)).await;
    assert!(got.iter().any(there), "{name} in {slot}: {got:?}");
}

pub async fn dig(client: &mut TestClient, stage: PlayerActionKind, at: [i32; 3], sequence: i32) {
    client
        .dig(stage, at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

/// Uses one `item` of the creative hotbar on the top face of the block at `at`.
pub async fn place(client: &mut TestClient, name: &str, at: [i32; 3], sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

/// Waits until the client sees `want` at `at`, however briefly it stays.
pub async fn passes(client: &mut TestClient, at: [i32; 3], want: &str) {
    let state = state_of(want).unwrap();
    let time = Duration::from_secs(30);
    let got = client.wait_for_block(at, state, time).await.unwrap();
    assert!(got, "{want} at {at:?} {:#?}", logs::lines());
}

/// Sends a dig that changes nothing and waits for its acknowledgement: the instance has then
/// handled all that the client sent before, and the client has read what that showed.
pub async fn handled(client: &mut TestClient) -> Vec<Seen> {
    // Far above the sequence numbers that the tests count themselves.
    static SEQUENCE: AtomicI32 = AtomicI32::new(1_000);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let stage = PlayerActionKind::AbortDestroyBlock;
    dig(client, stage, [0, 0, 0], sequence).await;
    seen_until_ack(client, sequence).await
}

/// Waits until the client sees all of `want` at once, and checks that it does.
pub async fn sees(client: &mut TestClient, want: &[([i32; 3], Option<u32>)]) {
    let holds = |([x, y, z], state): &([i32; 3], Option<u32>), c: &TestClient| {
        c.block_at(*x, *y, *z) == *state
    };
    seen_until(client, |c, _| want.iter().all(|w| holds(w, c))).await;
    assert_blocks(client, want);
}

pub fn assert_blocks(client: &TestClient, want: &[([i32; 3], Option<u32>)]) {
    for ([x, y, z], state) in want {
        assert_eq!(client.block_at(*x, *y, *z), *state, "at {x} {y} {z}");
    }
}

/// Uses what the main hand holds, such as a drink.
pub async fn use_main_hand(client: &mut TestClient, sequence: i32) {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
        .await
        .unwrap();
}
