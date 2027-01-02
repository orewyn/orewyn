//! Compasses that point at a lodestone or at the place of death, as a client sees it (issue
//! #1338).

use std::path::Path;

use crate::common;
use common::beds::{die_and_respawn, killer, stand, target, walk_to_ann};
use common::building::world;
use common::inventory::{Player, some};
use common::scene;
use common::status::online;
use common::worlds::seen_until;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, Stack};

/// The lodestone, on the floor, in reach of a player at the spawn point.
const AT: [i32; 3] = [2, 63, 0];

/// The hotbar slots of the window.
const FIRST: usize = 36;

/// The components of a slot of the player's window, as their debug text.
fn components(player: &Player, slot: usize) -> String {
    let found = player.own.components.iter().find(|(s, _)| *s == slot);
    found.map(|(_, text)| text.clone()).unwrap_or_default()
}

fn held(player: &Player, slot: usize) -> Option<Stack> {
    let found = player.own.slots.iter().find(|(s, _)| *s == slot);
    found.map(|(_, stack)| *stack)
}

#[tokio::test]
async fn a_lodestone_binds_one_compass_until_it_is_gone() {
    let instance = scene::start(&world("survival", 8.5, None), "stone").await;
    let mut bob = Player::new(stand(&instance, "Bob", 0.5).await);
    scene::block(&instance, [2, 63, 0], "minecraft:lodestone");
    scene::give(&instance, "Bob", "compass", 2);
    bob.until(|p| held(p, FIRST) == some("compass", 2)).await;

    bob.client.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let locked = |s: &Seen| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.lodestone_compass.lock");
    let second = some("compass", 1);
    let split =
        |s: &Seen| matches!(s, Seen::Screen(s) if s.window == 0 && s.at(FIRST + 1) == second);
    let all = |got: &[Seen]| got.iter().any(locked) && got.iter().any(split);
    let got = seen_until(&mut bob.client, |_, got| all(got)).await;
    assert!(got.iter().any(locked), "{got:?}");
    let screen = got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.clone()),
        _ => None,
    });
    bob.own = screen.unwrap();
    assert_eq!(held(&bob, FIRST), some("compass", 1));
    assert_eq!(held(&bob, FIRST + 1), some("compass", 1));
    assert_eq!(
        components(&bob, FIRST),
        "",
        "the rest of the stack is plain"
    );
    let bound = components(&bob, FIRST + 1);
    assert!(bound.contains("x: 2, y: 63, z: 0"), "{bound}");

    scene::block(&instance, [2, 63, 0], "minecraft:air");
    bob.until(|p| !components(p, FIRST + 1).contains("x: 2"))
        .await;
    let lost = components(&bob, FIRST + 1);
    assert!(lost.contains("LodestoneTracker"), "{lost}");
    instance.shutdown().await;
}

/// The dimension of the lodestone of the compass in the saved inventory of the player.
fn saved_target(save: &Path) -> Option<String> {
    let mut files = std::fs::read_dir(save.join("players/data")).unwrap();
    let file = files.find_map(|f| {
        let path = f.unwrap().path();
        path.extension().is_some_and(|x| x == "dat").then_some(path)
    });
    let root = read_gzip_nbt(&file?).unwrap();
    let Some(Nbt::List(items)) = root.get("Inventory") else {
        return None;
    };
    let compound = |at: &NbtCompound, key| at.get(key).and_then(Nbt::as_compound).cloned();
    items.items().iter().find_map(|item| {
        let components = compound(item.as_compound()?, "components")?;
        let tracker = compound(&components, "minecraft:lodestone_tracker")?;
        let target = compound(&tracker, "target")?;
        Some(target.get("dimension")?.as_str()?.to_owned())
    })
}

#[tokio::test]
async fn a_saved_compass_names_the_dimension_as_vanilla_does_and_still_finds_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = world("survival", 8.5, Some(&path));
    let instance = scene::start(&config, "stone").await;
    let mut bob = Player::new(stand(&instance, "Bob", 0.5).await);
    scene::block(&instance, AT, "minecraft:lodestone");
    scene::give(&instance, "Bob", "compass", 1);
    bob.until(|p| held(p, FIRST) == some("compass", 1)).await;
    bob.client.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    bob.until(|p| components(p, FIRST).contains("x: 2")).await;
    drop(bob);
    instance.shutdown().await;
    assert_eq!(saved_target(&path).as_deref(), Some("minecraft:overworld"));

    // Back in memory it names the world again: the compass loses a lodestone that goes.
    let instance = scene::start(&config, "stone").await;
    let mut bob = Player::new(stand(&instance, "Bob", 0.5).await);
    scene::block(&instance, AT, "minecraft:air");
    bob.until(|p| {
        let now = components(p, FIRST);
        now.contains("LodestoneTracker") && !now.contains("x: 2")
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_hears_where_it_died_on_respawn_and_on_the_next_join() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 8.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    assert_eq!(bob.last_death, None);
    let id = target(&mut ann).await.unwrap();

    walk_to_ann(&mut bob).await;
    die_and_respawn(&mut ann, &mut bob, id, |_| true).await;
    let died = Some(("orewyn:world".to_owned(), [5, 63, 0]));
    assert_eq!(bob.last_death, died);

    drop(bob);
    online(&instance, 1).await;
    let bob = stand(&instance, "Bob", 0.5).await;
    assert_eq!(bob.last_death, died);
    instance.shutdown().await;
}
