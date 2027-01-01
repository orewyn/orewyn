//! `host:inventory` on the blocks that hold items and have no screen: a plugin fills a
//! composter, a campfire, a jukebox, a decorated pot, a chiseled bookshelf and a shelf.

use crate::common;
use crate::common::recipes;
use crate::common::scene;

use common::building::{start_plugins, state_of};
use common::clock::hurry;
use common::inventory::Player;
use common::plugins;
use common::worlds::{join, seen_for_ticks};

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";
/// The blocks, at the `z` of each in the row of the plugin.
const BLOCKS: [(i32, &str); 6] = [
    (-2, "composter"),
    (-1, "campfire"),
    (1, "jukebox"),
    (2, "decorated_pot"),
    (3, "chiseled_bookshelf"),
    (4, "oak_shelf"),
];

/// Says a word to the plugin and returns what answers it.
async fn say(ann: &mut Player, word: &str) -> String {
    ann.client.say(word).await.unwrap();
    let mut told = ann
        .until_said(|_, told| told.iter().any(|m| !m.starts_with('<')))
        .await;
    told.retain(|m| !m.starts_with('<'));
    told.join("\n")
}

fn block(ann: &Player, z: i32) -> Option<u32> {
    ann.client.block_at(2, 63, z)
}

/// Waits until the block at `z` of the row is `state`.
async fn shows(ann: &mut Player, z: i32, state: &str) {
    ann.until(|p| block(p, z) == state_of(state)).await;
}

#[tokio::test]
async fn a_plugin_moves_items_into_blocks_without_a_screen() {
    hurry();
    common::logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_inventory"))
        .toggle("test:kit", true)
        .toggle("test:editor", false);
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let stored = format!(
        "{WORLD}storage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.display()
    );
    let instance = start_plugins(&dir, &stored).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.until(|p| (-3..=4).all(|z| block(p, z).is_some())).await;
    for (z, name) in BLOCKS {
        scene::block(&instance, [2, 63, z], name);
    }
    for (z, name) in BLOCKS {
        shows(&mut ann, z, name).await;
    }

    let refused = say(&mut ann, "cram").await;
    assert!(refused.contains("holds one item"), "{refused}");
    assert!(refused.contains("does not compost"), "{refused}");

    ann.client.say("stock").await.unwrap();
    shows(&mut ann, -2, "composter[level=1]").await;
    shows(&mut ann, 1, "jukebox[has_record=true]").await;
    shows(&mut ann, 3, "chiseled_bookshelf[slot_2_occupied=true]").await;
    // The core shows what went in.
    assert_eq!(block(&ann, -2), state_of("composter[level=1]"));
    assert_eq!(block(&ann, 1), state_of("jukebox[has_record=true]"));
    assert_eq!(
        block(&ann, 3),
        state_of("chiseled_bookshelf[slot_2_occupied=true]")
    );
    assert_eq!(
        say(&mut ann, "peek").await,
        "1:  | 4: 0 minecraft:beef 1  | 1: 0 minecraft:music_disc_cat 1  | \
         1: 0 minecraft:stone 3  | 6: 2 minecraft:book 1  | 3: 1 minecraft:diamond 3 "
    );

    // The food cooks for 30 seconds and comes off the fire.
    let cooked = seen_for_ticks(&instance, &mut ann.client, 620).await;
    ann.take(cooked);
    let held = say(&mut ann, "peek").await;
    assert!(held.contains("| 4:  |"), "{held}");

    ann.client.say("unstock").await.unwrap();
    shows(&mut ann, 1, "jukebox[has_record=false]").await;
    assert_eq!(block(&ann, 1), state_of("jukebox[has_record=false]"));
    assert_eq!(
        say(&mut ann, "peek").await,
        "1:  | 4:  | 1:  | 1:  | 6:  | 3: "
    );

    // A campfire that was not there to refuse a stack keeps one item of it.
    // What `rush` would say comes before the answer to `rushed`.
    ann.client.say("rush").await.unwrap();
    let mut told = ann
        .until_said(|p, _| block(p, -3) == state_of("campfire"))
        .await;
    told.retain(|m| !m.starts_with('<'));
    told.push(say(&mut ann, "rushed").await);
    assert_eq!(told, ["0 minecraft:beef 1 "]);

    // The bone meal of a ready composter comes out.
    scene::block(&instance, [2, 63, -2], "composter[level=8]");
    shows(&mut ann, -2, "composter[level=8]").await;
    let ready = say(&mut ann, "peek").await;
    assert!(ready.starts_with("1: 0 minecraft:bone_meal 1 "), "{ready}");
    ann.client.say("unstock").await.unwrap();
    shows(&mut ann, -2, "composter").await;
    assert_eq!(block(&ann, -2), state_of("composter"));
    instance.shutdown().await;
}
