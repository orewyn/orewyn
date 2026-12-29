//! `host:inventory` on the blocks that hold items and have no screen: a plugin fills a
//! composter, a campfire, a jukebox, a decorated pot, a chiseled bookshelf and a shelf.

use crate::common;
use crate::common::clock::hurry;

use common::building::{start_plugins, state_of};
use common::inventory::Player;
use common::plugins;
use common::worlds::join;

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
    let mut told = ann.wait(500).await;
    told.retain(|m| !m.starts_with('<'));
    told.join("\n")
}

fn block(ann: &Player, z: i32) -> Option<u32> {
    ann.client.block_at(2, 63, z)
}

#[tokio::test]
async fn a_plugin_moves_items_into_blocks_without_a_screen() {
    hurry();
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_inventory")
        .toggle("test:kit", true)
        .toggle("test:editor", false);
    let instance = start_plugins(&dir, WORLD).await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(500).await;
    for (z, name) in BLOCKS {
        instance.command(&format!("setblock 2 63 {z} {name}"));
    }
    ann.wait(500).await;

    let refused = say(&mut ann, "cram").await;
    assert!(refused.contains("holds one item"), "{refused}");
    assert!(refused.contains("does not compost"), "{refused}");

    say(&mut ann, "stock").await;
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
    ann.wait(31_000).await;
    let held = say(&mut ann, "peek").await;
    assert!(held.contains("| 4:  |"), "{held}");

    say(&mut ann, "unstock").await;
    assert_eq!(block(&ann, 1), state_of("jukebox[has_record=false]"));
    assert_eq!(
        say(&mut ann, "peek").await,
        "1:  | 4:  | 1:  | 1:  | 6:  | 3: "
    );

    // A campfire that was not there to refuse a stack keeps one item of it.
    assert_eq!(say(&mut ann, "rush").await, "");
    assert_eq!(say(&mut ann, "rushed").await, "0 minecraft:beef 1 ");

    // The bone meal of a ready composter comes out.
    instance.command("setblock 2 63 -2 composter[level=8]");
    ann.wait(300).await;
    let ready = say(&mut ann, "peek").await;
    assert!(ready.starts_with("1: 0 minecraft:bone_meal 1 "), "{ready}");
    say(&mut ann, "unstock").await;
    assert_eq!(block(&ann, -2), state_of("composter"));
    instance.shutdown().await;
}
