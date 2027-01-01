//! What a test arranges before it looks: the commands of `test/plugins/scene`, which makes
//! each change on public calls. A test uses these and no built-in command.
//! `who` is a player's name or a selector. A scene is in the default world, or [`In`] another.

use std::path::PathBuf;
use std::sync::LazyLock;

use orewyn::instance::Instance;

use super::building::providers;
use super::clock::count_ticks;
use super::plugins::{Dir, config, manifest, stage, write_package};

mod players;

pub use players::*;

const PERMISSIONS: &str = "[permissions]\nrequest = [\"host:blocks/read\", \
    \"host:blocks/write\", \"host:display/write\", \"host:entities/any\", \"host:entities/write\", \
    \"host:instance/manage\", \
    \"host:inventory/read\", \"host:inventory/write\", \"host:log/write\", \"host:players/change\", \
    \"host:clients/manage\", \"host:players/message\", \"host:players/state\", \
    \"host:registry/read\", \"host:worlds/manage\", \"host:worlds/read\"]";

const ID: &str = "test:scene";

/// An [`Instance`], for its default world, or [`In`].
pub trait Stage {
    /// Runs `/scene <verb> <world> <rest>`.
    fn arrange(&self, verb: &str, rest: &str);
}

impl Stage for Instance {
    fn arrange(&self, verb: &str, rest: &str) {
        In(self, "orewyn:world").arrange(verb, rest);
    }
}

/// The world of this name on an instance.
pub struct In<'a>(pub &'a Instance, pub &'a str);

impl Stage for In<'_> {
    fn arrange(&self, verb: &str, rest: &str) {
        let Self(instance, world) = self;
        instance.command(&format!("scene {verb} {world} {rest}"));
    }
}

/// An instance with the scene plugin, on a world whose ground is `ground`, as
/// `building::start` takes them.
pub async fn start(extra: &str, ground: &str) -> Instance {
    let dir = cached(stage(&[("orewyn_test_scene", &[plugin()])]));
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

/// Puts the scene plugin beside the plugins of `dir`.
pub fn add(mut dir: Dir) -> Dir {
    let requested = write_package(&dir.path, 0, "orewyn_test_scene", &[plugin()]);
    dir.requested.extend(requested);
    cached(dir)
}

/// The top-level config line that loads the scene plugin, for a test that writes its whole
/// config. Such a test allows slow calls with `plugins::patient`.
pub fn line() -> String {
    // Each test is a process of its own. The directory stays, as the instances keep reading it.
    static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
        let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
        let dir = tmp.join(format!("scene-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        write_package(&dir, 0, "orewyn_test_scene", &[plugin()]);
        dir
    });
    let cache = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("scene-cache");
    format!(
        "plugins = {{ dir = {:?}, cache-dir = {:?}, approve-all-permissions = true }}\n",
        DIR.display().to_string(),
        cache.display().to_string()
    )
}

/// The manifest of the scene plugin, for a test that stages it beside its own.
pub fn plugin() -> String {
    manifest(ID, PERMISSIONS)
}

/// Each test is a process of its own: the cache spares it compiling the plugin.
fn cached(dir: Dir) -> Dir {
    if dir.cache.is_some() {
        return dir;
    }
    dir.cache(&std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("scene-cache"))
}

fn words([x, y, z]: [i32; 3]) -> String {
    format!("{x} {y} {z}")
}

/// Sets a block, such as `chest[facing=east]{Items:[]}`: as `/setblock` writes it. As there,
/// the chunk must be loaded.
pub fn block(stage: &impl Stage, position: [i32; 3], text: &str) {
    fill(stage, position, position, text);
}

/// Sets two blocks in one command, in order, as [`block`] writes them but without spaces.
pub fn blocks(stage: &impl Stage, [first, second]: [([i32; 3], &str); 2]) {
    let (at, next) = (words(first.0), words(second.0));
    stage.arrange("blocks", &format!("{at} {next} {} {}", first.1, second.1));
}

/// Fills the box between two corners with a block, as [`block`] writes it. `replace <name>`
/// after it changes only the blocks of that name, as the last tick left them; ` strict` at the
/// end leaves the neighbours as they are.
pub fn fill(stage: &impl Stage, first: [i32; 3], opposite: [i32; 3], text: &str) {
    stage.arrange(
        "fill",
        &format!("{} {} {text}", words(first), words(opposite)),
    );
}

/// Puts one of an item into a slot of the container at a position.
pub fn put(stage: &impl Stage, position: [i32; 3], slot: u8, name: &str) {
    stage.arrange("put", &format!("{} {slot} {name}", words(position)));
}

/// Lays one item on a block, which no player picks up.
pub fn item(stage: &impl Stage, position: [i32; 3], name: &str) {
    stage.arrange("item", &format!("{} {name}", words(position)));
}

/// Summons a mob or a lightning bolt, with `data` as SNBT or with none when it is empty.
pub fn summon(stage: &impl Stage, kind: &str, [x, y, z]: [f64; 3], data: &str) {
    stage.arrange("summon", &format!("{kind} {x} {y} {z} {data}"));
}

/// Moves `who` to a position, looking to yaw 0 and pitch 0.
pub fn teleport(stage: &impl Stage, who: &str, [x, y, z]: [f64; 3]) {
    stage.arrange("teleport", &format!("{who} {x} {y} {z}"));
}

/// Moves `who` to where the entity `whom` is.
pub fn meet(stage: &impl Stage, who: &str, whom: &str) {
    stage.arrange("meet", &format!("{who} {whom}"));
}

fn set(stage: &impl Stage, setting: &str, value: &str) {
    stage.arrange("set", &format!("{setting} {value}"));
}

/// Sets a game rule.
pub fn gamerule(stage: &impl Stage, rule: &str, value: impl std::fmt::Display) {
    set(stage, "gamerule", &format!("{rule} {value}"));
}

/// Sets the time in ticks: 0 is sunrise, 6000 noon, 13000 night.
pub fn time(stage: &impl Stage, ticks: u64) {
    set(stage, "time", &ticks.to_string());
}

/// Sets `clear`, `rain` or `thunder`, and after a space optionally its length in ticks.
pub fn weather(stage: &impl Stage, weather: &str) {
    set(stage, "weather", weather);
}

/// Sets `peaceful`, `easy`, `normal` or `hard`.
pub fn difficulty(stage: &impl Stage, difficulty: &str) {
    set(stage, "difficulty", difficulty);
}

/// Freezes or unfreezes the game: blocks and entities stand still, while plugins act.
pub fn freeze(stage: &impl Stage, frozen: bool) {
    set(stage, "freeze", &frozen.to_string());
}

/// Puts the world border around `x`, `z`, at this width.
pub fn border(stage: &impl Stage, [x, z]: [f64; 2], width: f64) {
    set(stage, "border", &format!("{x} {z} {width}"));
}

/// Forces the chunk of the block at `x`, `z` to stay loaded.
pub fn forceload(stage: &impl Stage, [x, z]: [i32; 2]) {
    set(stage, "forceload", &format!("{x} {z}"));
}
