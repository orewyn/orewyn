//! `host:entities`: a plugin makes loose items, experience orbs, primed TNT, projectiles,
//! falling blocks and minecarts that the core runs, and finds, takes and pushes them. It
//! also summons a mob with NBT.

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use crate::common;
use crate::common::movement::PATIENCE;
use crate::minecarts::open;

use common::answers;
use common::building::{joined, registry_id, start_plugins, state_of, world};
use common::holds::until_holds;
use common::inventory::Player;
use common::plugins::{self, Dir};
use common::worlds::{entity_kind, join, others_until, seen};
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, ItemStack};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::{Other, Seen, TestClient};

async fn start(dir: &Dir) -> Instance {
    common::logs::capture();
    start_plugins(dir, &world("creative", 0.5, None)).await
}

/// Sends a command and reads the messages up to the one that starts with `last`.
pub(super) async fn run(client: &mut TestClient, command: &str, last: &str) -> Vec<String> {
    client.command(command).await.unwrap();
    let mut said = Vec::new();
    while said.last().is_none_or(|m: &String| !m.starts_with(last)) {
        match client.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => panic!("no `{last}`: {said:?} {:#?}", common::logs::lines()),
        }
    }
    said
}

fn shows(client: &TestClient, name: &str) -> bool {
    let kind = entity_kind(name);
    client.entities().any(|e| e.kind == kind)
}

#[tokio::test]
async fn a_plugin_makes_finds_takes_and_pushes_what_the_core_runs() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    // The reads are published from the tick after the plugin's import.
    run(&mut ann, "made build", "built").await;
    until_holds(&mut ann, |c| c.block_at(5, 63, 3) == state_of("chest")).await;

    let said = run(&mut ann, "made spawn", "spawned").await;
    assert_eq!(said.last().unwrap(), "spawned, refused [true, true, true]");
    let all = ["item", "tnt", "arrow", "minecart"];
    until_holds(&mut ann, |c| all.iter().all(|name| shows(c, name))).await;
    for name in all {
        assert!(shows(&ann, name), "no {name}: {:#?}", common::logs::lines());
    }
    // The fuse of 40 ticks ends and the sand lands.
    let landed = state_of("sand");
    until_holds(&mut ann, |c| {
        !shows(c, "tnt") && c.block_at(2, 63, 6) == landed
    })
    .await;
    assert!(!shows(&ann, "tnt"));

    let said = run(&mut ann, "made found", "done").await;
    assert_eq!(
        said,
        [
            "item minecraft:diamond 3",
            "cart minecart moved=false",
            "done, fell=true"
        ]
    );
    run(&mut ann, "made act", "acted").await;
    let want = [
        "cart minecart moved=true",
        "chest minecraft:diamond 2",
        "done, fell=true",
    ];
    // The pushed cart takes some ticks to move.
    let deadline = clock::now() + PATIENCE;
    let mut said = run(&mut ann, "made found", "done").await;
    while said != want && clock::now() < deadline {
        // A second apart, so that the commands are no spam.
        seen(&mut ann, 1_000).await;
        said = run(&mut ann, "made found", "done").await;
    }
    assert_eq!(said, want);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_picks_up_the_experience_that_a_plugin_drops() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    // A player in creative takes no orbs.
    scene::gamemode(&instance, "Ann", "survival");
    let survival = Seen::GameMode(0);
    answers::seen_until(&mut ann, |got| got.contains(&survival)).await;

    let said = run(&mut ann, "made orbs", "dropped").await;
    assert_eq!(said.last().unwrap(), "dropped, refused true");
    let total = |got: &[Seen]| {
        got.iter().rev().find_map(|s| match s {
            Seen::Experience { total, .. } => Some(*total),
            _ => None,
        })
    };
    let got = answers::seen_until(&mut ann, |got| total(got) == Some(10)).await;
    assert_eq!(total(&got), Some(10), "{got:?}");
    instance.shutdown().await;
}

/// Reads what `client` is shown until the summoned zombie is there with its name and gear.
async fn guard_in(client: &mut TestClient) {
    let zombie = registry_id("entity_type", "zombie");
    let helmet = registry_id("item", "iron_helmet");
    let sword = registry_id("item", "iron_sword");
    let mut seen = Vec::new();
    let deadline = clock::now() + PATIENCE;
    loop {
        let found = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == zombie => Some(*id),
            _ => None,
        });
        let named = seen.iter().any(|o| {
            matches!(o, Other::Described { id, values }
                if Some(*id) == found && values.iter().any(|(index, _)| *index == 2))
        });
        let worn: Vec<_> = seen
            .iter()
            .filter_map(|o| match o {
                Other::Equipped { id, slots } if Some(*id) == found => Some(slots),
                _ => None,
            })
            .flatten()
            .collect();
        if named && worn.contains(&&(0, Some(sword))) && worn.contains(&&(5, Some(helmet))) {
            return;
        }
        let more = client.others_for(Duration::from_millis(300)).await.unwrap();
        assert!(clock::now() < deadline, "no guard: {seen:?} {more:?}");
        seen.extend(more);
    }
}

#[tokio::test]
async fn a_summoned_mob_has_its_name_and_gear_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = scene::add(plugins::package_of("orewyn_test_entities"));

    let instance = start_plugins(&plugins_dir, &extra).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.command("made guard").await.unwrap();
    guard_in(&mut ann).await;
    instance.shutdown().await;

    let instance = start_plugins(&plugins_dir, &extra).await;
    // Waiting for the chunks would drop the zombie, which comes with them.
    let (mut ann, _) = join(&instance, "Ann").await;
    guard_in(&mut ann).await;
    instance.shutdown().await;
}

/// Reads what `client` is shown until there is a chest minecart with a name that shows.
/// Returns its entity ID.
async fn named_cart_in(client: &mut TestClient) -> i32 {
    let cart = entity_kind("chest_minecart");
    let mut seen = Vec::new();
    let deadline = clock::now() + PATIENCE;
    loop {
        let found = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == cart => Some(*id),
            _ => None,
        });
        let told = |wanted: u8| {
            seen.iter().any(|o| {
                matches!(o, Other::Described { id, values }
                    if Some(*id) == found && values.iter().any(|(index, _)| *index == wanted))
            })
        };
        // The custom name, and that it shows.
        if let Some(id) = found.filter(|_| told(2) && told(3)) {
            return id;
        }
        let more = client.others_for(Duration::from_millis(300)).await.unwrap();
        assert!(
            clock::now() < deadline,
            "no named cart: {seen:?} {more:?} {:#?}",
            common::logs::lines()
        );
        seen.extend(more);
    }
}

#[tokio::test]
async fn a_minecart_from_an_item_has_its_name_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = scene::add(plugins::package_of("orewyn_test_entities"));

    common::logs::capture();
    let instance = start_plugins(&plugins_dir, &extra).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.command("made named").await.unwrap();
    named_cart_in(&mut ann).await;
    instance.shutdown().await;

    let instance = start_plugins(&plugins_dir, &extra).await;
    // Waiting for the chunks would drop the cart, which comes with them.
    let (mut ann, _) = join(&instance, "Ann").await;
    named_cart_in(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_named_minecart_has_its_name_on_its_screen_and_on_its_item() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.command("made named").await.unwrap();
    let cart = named_cart_in(&mut ann).await;
    let mut ann = Player::new(ann);
    open(&mut ann, cart).await;
    assert_eq!(ann.title, "Post");
    ann.close().await;

    // In creative a broken cart leaves no item.
    scene::gamemode(&instance, "Ann", "survival");
    scene::block(&instance, [0, 63, 2], "fire");
    let value = TextComponent::from_nbt(Nbt::String("Post".into())).unwrap();
    let name = DataComponent::CustomName { value };
    let named = |got: &[Other]| {
        got.iter().any(|o| {
            matches!(o, Other::Described { values, .. } if values.iter().any(|(_, v)| matches!(v,
                EntityDataValue::ItemStack { value: ItemStack::Stack { components, .. } }
                    if components.changes.added.contains(&name))))
        })
    };
    let got = others_until(&mut ann.client, named).await;
    assert!(named(&got), "{got:?}");
    instance.shutdown().await;
}
