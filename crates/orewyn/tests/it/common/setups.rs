//! More of what the tests of placing, digging and plugins share: worlds with mobs, instances
//! with plugins, and Ann with items in her hands.

use super::answers::seen_until;
use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::sync::LazyLock;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::DataComponent;
use orewyn::tools::testclient::{Screen, Seen, TestClient};

use super::building::{HOTBAR, assert_blocks, item, joined, providers, start, state_of, world};
use super::inventory::Player;
use super::movement::PATIENCE;
use super::plugins::{self, Dir};
use super::scene;
use super::worlds::{join, seen};

/// `config`, a [`world`], with the vanilla physics and the bodies of the vanilla mobs.
pub fn with_mobs(config: &str) -> String {
    let parts = "physics = \"vanilla:physics\"\nmobs = \"test:stock\"\ngenerator";
    stocked(&config.replace("generator", parts))
}

/// The package of `test:stock`, which every test of one process shares.
static STOCK: LazyLock<Dir> = LazyLock::new(|| plugins::package_of("orewyn_test_stock"));

/// `config` with the plugin `test:stock`, which a world that names it in `mobs` takes the
/// bodies of its mobs from. A mob of it has no mind, so it stays where it is.
pub fn stocked(config: &str) -> String {
    let at = config.find("[worlds").unwrap_or(config.len());
    format!("{}{}{}", &config[..at], stock_tables(), &config[at..])
}

fn stock_tables() -> String {
    let dir = STOCK.path.display().to_string();
    format!(
        "[plugins]\ndir = {dir:?}\ncache-dir = \"\"\n{}",
        STOCK.plugin_tables()
    )
}

/// `config` without what [`stocked`] added, for a config that loads the plugins of `dir`: the
/// package of `test:stock` goes there, and the second value is its tables.
pub fn restocked(config: &str, dir: &Dir) -> (String, String) {
    // Only a test that called `stocked` needs the package: looking must not load it.
    let tables = LazyLock::get(&STOCK).map(|_| stock_tables());
    let Some(tables) = tables.filter(|tables| config.contains(tables)) else {
        return (config.to_owned(), String::new());
    };
    let package = "orewyn_test_stock.wasm";
    let target = dir.path.join(package);
    if !target.exists() {
        std::fs::copy(STOCK.path.join(package), target).unwrap();
    }
    let has_stock = dir.requested.iter().any(|(id, _)| id == "test:stock");
    let tables_too = if has_stock {
        String::new()
    } else {
        STOCK.plugin_tables()
    };
    (config.replace(&tables, ""), tables_too)
}

/// Starts the plugins of `dir` on the flat world of [`providers`] with stone ground.
pub async fn start_plugins(dir: &Dir, extra: &str) -> Instance {
    started(plugins::config(dir, extra)).await
}

/// [`start_plugins`] with a config that the test made itself.
pub async fn started(config: Config) -> Instance {
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Gives Ann each of `items`, and waits 300 ms after each.
pub async fn give_ann(instance: &Instance, ann: &mut Player, items: &[&str]) {
    for item in items {
        scene::stack(instance, "Ann", item);
        ann.wait(300).await;
    }
}

/// Fills Ann's first hotbar slot in creative mode and then returns to survival.
pub async fn hold_in_survival(
    instance: &Instance,
    ann: &mut Player,
    name: &str,
    count: i32,
    components: Vec<DataComponent>,
) {
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
    ann.client
        .set_creative_stack(HOTBAR, item(name), count, components)
        .await
        .unwrap();
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
}

/// Waits until the console has run what it was told before: it runs its commands in order, so a
/// message that it sends `player`, named `name`, comes after them. Returns the chat messages that
/// came before that one.
pub async fn caught_up(instance: &Instance, player: &mut Player, name: &str) -> Vec<String> {
    instance.command(&format!("tellraw {name} \"caught up\""));
    let deadline = clock::now() + PATIENCE;
    let mut said = Vec::new();
    while !said.iter().any(|m| m == "caught up") {
        assert!(clock::now() < deadline, "{said:?}");
        said.extend(player.wait(100).await);
    }
    said.retain(|m| m != "caught up");
    said
}

/// The player's inventory as the last screen of window 0 in `events` shows it.
pub fn inventory(events: &[Seen]) -> Option<&Screen> {
    events.iter().rev().find_map(|e| match e {
        Seen::Screen(s) if s.window == 0 => Some(s),
        _ => None,
    })
}

/// Joins `name`, who stands at the spawn point, and reads for `ms` milliseconds.
pub async fn standing(instance: &Instance, name: &str, ms: u64) -> Player {
    let (mut client, _) = join(instance, name).await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut player = Player::new(client);
    player.wait(ms).await;
    player
}

/// Ann on an instance that starts again. What came with the join is gone, so she leaves and
/// comes back to see what the world kept.
pub async fn rejoined(config: &str) -> (Instance, TestClient) {
    let instance = start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
    (instance, ann)
}

/// The package of `test:stock` with lists of the monsters that spawn: zombies in the plains
/// and pillagers at their outposts.
pub fn hostile() -> Dir {
    plugins::package_of("orewyn_test_stock").file(
        "test:stock",
        "config.toml",
        "monsters = true\noutposts = true\n",
    )
}

/// [`world`] in memory, with the spawn on the ground, vanilla's physics and its mob bodies.
pub fn mob_world(mode: &str) -> String {
    with_mobs(&world(mode, 0.5, None))
}

/// Waits up to five seconds for the block at `at` to be `want`, and checks that it is.
pub async fn settles(client: &mut TestClient, at: [i32; 3], want: &str) {
    let want = state_of(want);
    let [x, y, z] = at;
    for _ in 0..50 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}

/// Puts one `name` with `components` into `slot` of Ann, who is in survival afterwards. Each
/// step waits for the one before it: the mode, the slot, the mode again.
pub async fn fill_in_survival(
    instance: &Instance,
    ann: &mut TestClient,
    slot: i16,
    name: &str,
    components: Vec<DataComponent>,
) {
    instance.command("gamemode creative Ann");
    told(ann, |s| *s == Seen::GameMode(1)).await;
    ann.set_creative_stack(slot, item(name), 1, components)
        .await
        .unwrap();
    // Answered after the packet before it, which needs the creative mode.
    ann.request_statistics().await.unwrap();
    told(ann, |s| matches!(s, Seen::Statistics(_))).await;
    instance.command("gamemode survival Ann");
    told(ann, |s| *s == Seen::GameMode(0)).await;
}

/// Waits until the client sees what is `wanted`.
pub async fn told(client: &mut TestClient, wanted: impl Fn(&Seen) -> bool) {
    let got = seen_until(client, |got| got.iter().any(&wanted)).await;
    assert!(got.iter().any(&wanted), "{got:?}");
}

/// Starts an instance where `test:stations` claims the one kind of block, and nothing else.
/// The plugin stays as long as the returned folder.
pub async fn start_claiming(block: &str, station: &str, config: &str) -> (Instance, Dir) {
    let manifest = format!(
        "id = \"test:stations\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:log/write\", \"host:recipes/read\"]\n\
         [blocks]\n\"minecraft:{block}\" = [\"{station}\"]\n"
    );
    let dir = plugins::stage(&[("orewyn_test_stations", &[manifest])]);
    let instance = start_plugins(&dir, config).await;
    (instance, dir)
}
