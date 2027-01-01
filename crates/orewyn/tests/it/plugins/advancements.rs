//! `host:advancements`: a plugin adds an advancement, and a client earns it, sees its toast
//! and gets its rewards.

use crate::common;
use crate::common::clock::during;
use crate::common::scene;

use common::building::providers;
use common::folders::{pack_meta, vanilla_advancements};

use common::holds::given;
use common::movement::PATIENCE;
use common::plugins;
use common::reload;
use common::worlds::{join, none_in, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

const PLUGIN: &str = "test:advancements";

/// Advancements look at where a player is, so the world needs chunks.
pub(super) const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";

#[derive(Debug, Default)]
pub(super) struct Told {
    pub(super) toasts: Vec<String>,
    pub(super) obtained: Vec<String>,
    pub(super) messages: Vec<String>,
    experience: Option<i32>,
}

impl Told {
    fn of(seen: Vec<Seen>) -> Self {
        let mut told = Self::default();
        for event in seen {
            match event {
                Seen::Advancements { toasts, obtained } => {
                    told.toasts.extend(toasts);
                    told.obtained.extend(obtained.into_iter().map(|(a, _)| a));
                }
                Seen::Message(message) => told.messages.push(message),
                Seen::Experience { total, .. } => told.experience = Some(total),
                _ => {}
            }
        }
        told
    }

    fn earned(&self) -> bool {
        self.obtained.iter().any(|a| a == "test:stick")
    }

    fn toasted(&self, id: &str) -> bool {
        self.toasts.iter().any(|t| t == id)
    }

    pub(super) fn says(&self, part: &str) -> bool {
        self.messages.iter().any(|m| m.contains(part))
    }
}

/// What the client hears in `ms` milliseconds, for the tests of progress.
pub(super) async fn heard(client: &mut TestClient, ms: u64) -> Told {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    Told::of(during(client, ms, read).await)
}

/// What the client hears until `done` holds for all of it. Not `worlds::seen`, which leaves
/// out what this test is about.
pub(super) async fn heard_until(client: &mut TestClient, done: impl Fn(&Told) -> bool) -> Told {
    let done = |seen: &[Seen]| done(&Told::of(seen.to_vec()));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    Told::of(until(client, read, done).await)
}

#[tokio::test]
async fn a_plugin_advancement_is_earned_and_rewarded_and_outlives_the_plugin() {
    common::logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_advancements"));
    let extra = format!("keep-alive-interval-ms = 100\n{}{WORLD}", reload::FAST);
    let mut running = reload::start_on(dir, &extra, "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    // The plugin tells them in this order.
    let told = heard_until(&mut ann, |t| t.says("test:title")).await;
    assert!(told.says("the icon is not an item"), "{told:?}");
    assert!(told.says("test:title: `title` is not"), "{told:?}");
    assert!(told.says("test:air: the icon"), "{told:?}");

    // A busy machine may not have sent the block that she places on yet.
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    // Placed by Ann's own action, which the kernel takes while a tick's events run.
    given(&running.instance, &mut ann, "Ann", "cobblestone").await;
    ann.select_slot(0).await.unwrap();
    ann.use_item_on([2, 62, 0], BlockFace::Up, 1).await.unwrap();
    let told = heard_until(&mut ann, |t| t.says("reward: test:press")).await;
    assert!(told.says("reward: test:press"), "{told:?}");

    scene::give(&running.instance, "Ann", "stick", 1);
    let rewarded = |t: &Told| {
        t.earned()
            && t.says("reward: test:cheer")
            && t.experience == Some(14)
            && t.toasted("test:stick")
    };
    let told = heard_until(&mut ann, rewarded).await;
    assert!(told.earned(), "{told:?}");
    assert!(told.toasts.iter().any(|t| t == "test:stick"), "{told:?}");
    assert!(told.says("reward: test:cheer"), "{told:?}");
    // The experience and the loot of the reward, once for `test:stick` and once for the
    // plugin's `minecraft:mine`, which the same stick earns.
    assert_eq!(told.experience, Some(14), "{told:?}");
    running.instance.command("clear Ann diamond");
    running.wait_for_log(&["Removed 2 item(s)"]).await;
    assert!(common::logs::has_line(&["left out", "test:orphan"]));

    // Turned off, its advancement goes from the screen.
    let from = common::logs::lines().len();
    running.dir.toggles.push((PLUGIN.to_owned(), false));
    running.save_config();
    assert!(running.reload_applied(from, PLUGIN).await);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let earned = |s: &Seen| Told::of(vec![s.clone()]).earned();
    none_in(&mut ann, 1000, read, earned).await;

    // Turned on again, the player still has it, and it is not earned a second time.
    let from = common::logs::lines().len();
    running.dir.toggles.push((PLUGIN.to_owned(), true));
    running.save_config();
    assert!(running.reload_applied(from, PLUGIN).await);
    let told = heard_until(&mut ann, Told::earned).await;
    assert!(told.earned(), "{told:?}");
    assert!(!told.says("chat.type.advancement"), "{told:?}");
    assert!(!told.says("reward:"), "{told:?}");
    let again = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("chat.type.advancement") || m.contains("reward:"));
    none_in(&mut ann, 1000, read, again).await;
    running.shutdown().await;
}

/// Orewyn holds no advancement, so the plugin's `minecraft:mine` is taken and earned.
#[tokio::test]
async fn a_plugin_adds_under_vanillas_names() {
    let dir = scene::add(plugins::package_of("orewyn_test_advancements"));
    let running = reload::start_on(dir, WORLD, "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    // The last of what the plugin tells: a refusal of `minecraft:mine` would be before it.
    let told = heard_until(&mut ann, |t| t.says("test:title")).await;
    assert!(told.says("the icon is not an item"), "{told:?}");
    assert!(!told.says("minecraft:mine"), "{told:?}");

    scene::give(&running.instance, "Ann", "stick", 1);
    let told = heard_toast(&mut ann, "minecraft:mine").await;
    assert!(
        told.toasts.iter().any(|t| t == "minecraft:mine"),
        "{told:?}"
    );
    running.shutdown().await;
}

/// What the client hears until the toast of `id` comes.
async fn heard_toast(client: &mut TestClient, id: &str) -> Told {
    heard_until(client, |t| t.toasted(id)).await
}

/// A pack's `minecraft:mine`, which an apple earns, holds over the plugin's, which a stick
/// earns.
#[tokio::test]
async fn a_packs_advancement_wins_over_a_plugins_under_vanillas_names() {
    let dir = scene::add(plugins::package_of("orewyn_test_advancements"));
    let world = dir.path.join("world");
    pack_meta(&world, "p");
    let file = world.join("datapacks/p/data/minecraft/advancement/mine.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let apple = r#"{"display": {"icon": {"id": "minecraft:apple"}, "title": "Apple",
            "description": "Have an apple"},
        "criteria": {"have": {"trigger": "minecraft:inventory_changed",
            "conditions": {"items": [{"items": "minecraft:apple"}]}}}}"#;
    std::fs::write(file, apple).unwrap();
    let path = world.display().to_string();
    let extra = format!("{WORLD}storage = \"vanilla:anvil\"\npath = {path:?}\n");
    let running = reload::start_on(dir, &extra, "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;

    scene::give(&running.instance, "Ann", "stick", 1);
    let told = heard_toast(&mut ann, "test:stick").await;
    assert!(told.earned(), "{told:?}");
    // One stick earns both at once, so the toast of `minecraft:mine` would be here.
    assert!(
        !told.toasts.iter().any(|t| t == "minecraft:mine"),
        "{told:?}"
    );
    scene::give(&running.instance, "Ann", "apple", 1);
    let told = heard_toast(&mut ann, "minecraft:mine").await;
    assert!(
        told.toasts.iter().any(|t| t == "minecraft:mine"),
        "{told:?}"
    );
    running.shutdown().await;
}

#[tokio::test]
async fn a_plugin_lists_the_advancements_and_grants_from_one_on() {
    let dir = scene::add(plugins::package_of("orewyn_test_advancements"));
    let world = dir.path.join("world");
    vanilla_advancements(&world);
    let path = world.display().to_string();
    // The config of the tests has their deadline: an unoptimized host takes over the 20 ms of an
    // instance to copy the whole list.
    let extra = format!("{WORLD}storage = \"vanilla:anvil\"\npath = {path:?}\n");
    let config = plugins::config(&dir, &extra);
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    let (mut ann, _) = join(&instance, "Ann").await;
    // What the plugin tells a player who enters, so that nothing of it is taken for the answer.
    heard_until(&mut ann, |t| t.says("test:title")).await;

    ann.command("from").await.unwrap();
    let node = "minecraft:story/mine_stone under minecraft:story/root: get_stone";
    let granted = |t: &Told| {
        let has = |id: &str| t.obtained.iter().any(|a| a == id);
        t.says(node) && has("minecraft:story/mine_stone") && has("minecraft:story/smelt_iron")
    };
    let told = heard_until(&mut ann, granted).await;
    assert!(told.says(node), "{told:?}");
    let has = |id: &str| told.obtained.iter().any(|a| a == id);
    assert!(has("minecraft:story/mine_stone"), "{told:?}");
    // Two steps further down, and nothing above.
    assert!(has("minecraft:story/smelt_iron"), "{told:?}");
    assert!(!has("minecraft:story/root"), "{told:?}");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let root = |s: &Seen| {
        let obtained = Told::of(vec![s.clone()]).obtained;
        obtained.iter().any(|a| a == "minecraft:story/root")
    };
    none_in(&mut ann, 500, read, root).await;
    instance.shutdown().await;
}
