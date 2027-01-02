//! Advancements whose conditions ask what a recipe was made of (issue #3739).

use crate::common::folders::vanilla_advancements;

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{GROUND, saved};
use crate::common::building::{joined, world};
use crate::common::inventory::{Player, some};
use crate::common::recipes;
use crate::common::scene::{self, start};

const SHERD: &str = "angler_pottery_sherd";
const POT: &str = "adventure/craft_decorated_pot_using_only_sherds";

/// Crafts a decorated pot at a table from `sherds` sherds and bricks for the other sides,
/// and returns what the player's advancements are saved as.
async fn craft_pot(sherds: u8) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    recipes::pack(&folder);
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::block(&instance, GROUND, "crafting_table");
    ann.wait(300).await;
    ann.use_on(GROUND).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();

    scene::give(&instance, "Ann", SHERD, sherds);
    if sherds < 4 {
        scene::give(&instance, "Ann", "brick", 4 - sherds);
    }
    // The hotbar, which `give` fills from the left.
    ann.until(|p| {
        let screen = p.open.as_ref();
        screen.is_some_and(|s| s.at(37).is_some() && (sherds == 4 || s.at(38).is_some()))
    })
    .await;
    // The back, the left, the right and the front of the pot.
    let mut sides = [2, 4, 6, 8].into_iter();
    for (from, count) in [(37, sherds), (38, 4 - sherds)] {
        if count == 0 {
            continue;
        }
        ann.click(window, from, 0, ContainerInput::Pickup).await;
        for side in sides.by_ref().take(usize::from(count)) {
            ann.click(window, side, 1, ContainerInput::Pickup).await;
        }
    }
    ann.until_shows(&[(0, some("decorated_pot", 1))]).await;
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.until_shows(&[(0, None), (2, None)]).await;
    drop(ann);
    instance.shutdown().await;
    saved(&folder)
}

#[tokio::test]
async fn a_pot_of_only_sherds_earns_its_advancement_and_one_with_a_brick_does_not() {
    let criterion = "pot_crafted_using_only_sherds";
    let done = |saved: &serde_json::Value| {
        saved[format!("minecraft:{POT}")]["criteria"][criterion].is_string()
    };

    let with_brick = craft_pot(3).await;
    assert!(!done(&with_brick), "{with_brick:#}");
    let only_sherds = craft_pot(4).await;
    assert!(done(&only_sherds), "{only_sherds:#}");
}
