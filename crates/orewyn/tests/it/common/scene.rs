//! What a test arranges before it looks: the commands of `test/plugins/scene`, which makes
//! each change on public calls. A test uses these and no built-in command.

use orewyn::instance::Instance;

use super::building::providers;
use super::clock::count_ticks;
use super::plugins::{Dir, config, manifest, stage};

const PERMISSIONS: &str = "[permissions]\nrequest = [\"host:blocks/read\", \
    \"host:blocks/write\", \"host:display/write\", \
    \"host:entities/write\", \
    \"host:inventory/write\", \
    \"host:log/write\", \"host:worlds/read\"]";

/// An instance with the scene plugin, on a world whose ground is `ground`, as
/// `building::start` takes them.
pub async fn start(extra: &str, ground: &str) -> Instance {
    // Each test is a process of its own: the cache spares it compiling the plugin.
    let cache = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("scene-cache");
    let dir = dir().cache(&cache);
    let config = config(&dir, extra);
    // The task, and with it the directory, lasts as long as the test's runtime.
    tokio::spawn(async move {
        let _dir = dir;
        std::future::pending::<()>().await;
    });
    Box::pin(Instance::start_full(
        &config,
        Vec::new(),
        None,
        &providers(ground),
    ))
    .await
    .inspect(count_ticks)
    .expect("instance starts")
}

fn dir() -> Dir {
    stage(&[("orewyn_test_scene", &[plugin()])])
}

/// The manifest of the scene plugin, for a test that stages it beside its own.
pub fn plugin() -> String {
    manifest("test:scene", PERMISSIONS)
}

/// Sets a block, by a name with all of its properties or none.
pub fn block(instance: &Instance, [x, y, z]: [i32; 3], state: &str) {
    instance.command(&format!("scene block {x} {y} {z} {state}"));
}

/// Puts one of an item into a slot of the container at a position.
pub fn put(instance: &Instance, [x, y, z]: [i32; 3], slot: u8, item: &str) {
    instance.command(&format!("scene put {x} {y} {z} {slot} {item}"));
}

/// Gives a player `count` of an item.
pub fn give(instance: &Instance, player: &str, item: &str, count: u8) {
    instance.command(&format!("scene give {player} {count} {item}"));
}

/// Lays one item on a block, which no player picks up.
pub fn item(instance: &Instance, [x, y, z]: [i32; 3], item: &str) {
    instance.command(&format!("scene item {x} {y} {z} {item}"));
}
