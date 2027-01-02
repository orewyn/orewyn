//! A lectern that a plugin claims for `page-turn`: `test:crops` sets the next block of a row
//! above it each time its book turns to another page.

use orewyn::instance::Instance;

use crate::common;
use common::building::{joined, providers, state_of, world};
use common::inventory::Player;
use common::plugins::{Dir, config, stage};
use common::scene;

const LECTERN: [i32; 3] = [1, 63, 1];
const NEXT: i32 = 2;
const TO_PAGE: i32 = 100;

const PLUGIN: &str = "id = \"test:crops\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\"]\n\
     [blocks]\n\"minecraft:lectern\" = [\"page-turn\"]\n";

/// A lectern whose book and quill of three pages is open at `page`.
fn open_at(page: i32) -> String {
    format!(
        "lectern[has_book=true]{{Book:{{id:\"minecraft:writable_book\",count:1,\
         components:{{\"minecraft:writable_book_content\":{{pages:[\"a\",\"b\",\"c\"]}}}}}},\
         Page:{page}}}"
    )
}

/// Waits until the block above the lectern says that the hook ran this often.
async fn ran(ann: &mut Player, times: usize) {
    let above = state_of(["air", "iron_block", "gold_block", "diamond_block"][times]);
    let [x, y, z] = LECTERN;
    ann.until(|ann| ann.client.block_at(x, y + 1, z) == above)
        .await;
}

async fn press(ann: &mut Player, button: i32) {
    let window = ann.window();
    ann.client.click_button(window, button).await.unwrap();
}

#[tokio::test]
async fn a_claimed_lectern_hears_of_each_other_page() {
    common::logs::capture();
    let dir: Dir = scene::add(stage(&[("orewyn_test_crops", &[PLUGIN.to_owned()])]));
    let config = config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);

    // A book that a lectern gets has turned no page.
    scene::block(&instance, LECTERN, &open_at(0));
    let [x, y, z] = LECTERN;
    let filled = state_of("lectern[has_book=true]");
    ann.until(|ann| ann.client.block_at(x, y, z) == filled)
        .await;
    ann.use_on(LECTERN).await;
    ann.until(|ann| ann.open.is_some()).await;
    ran(&mut ann, 0).await;

    press(&mut ann, NEXT).await;
    ran(&mut ann, 1).await;
    // The page that is already open.
    press(&mut ann, TO_PAGE + 1).await;
    ann.synced().await;
    ran(&mut ann, 1).await;

    // A plugin writes the block entity, as a command does.
    scene::block(&instance, LECTERN, &open_at(2));
    ran(&mut ann, 2).await;
    // Past the last page is the last page.
    scene::block(&instance, LECTERN, &open_at(9));
    scene::block(&instance, LECTERN, &open_at(0));
    ran(&mut ann, 3).await;
    ann.synced().await;
    ran(&mut ann, 3).await;
    instance.shutdown().await;
}
