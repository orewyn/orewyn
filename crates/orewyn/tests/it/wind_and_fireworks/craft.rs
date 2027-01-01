//! Rockets with a star, crafted by hand.

use crate::common::building::until_holds;
use crate::common::scene;
use crate::common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::TestClient;

/// Crafts three rockets with one star and puts them in `slot` of the inventory window:
/// gunpowder and dye make the star, then paper, gunpowder and the star make the rockets.
pub(super) async fn craft_starred(instance: &Instance, ann: &mut TestClient, slot: i16, from: i16) {
    for item in ["gunpowder 2", "red_dye 1", "paper 1"] {
        scene::stack(instance, "Ann", item);
    }
    until_holds(ann, from + 2, "paper").await;
    let [powder, dye, paper] = [from, from + 1, from + 2];
    for (at, button) in [
        (powder, 0),
        (1, 1),
        (powder, 0),
        (dye, 0),
        (2, 0),
        // The star leaves the grid, then goes back in beside what is added.
        (0, 0),
        (3, 0),
        (powder, 0),
        (1, 0),
        (paper, 0),
        (2, 0),
        (0, 0),
        (slot, 0),
    ] {
        ann.click(0, at, button, ContainerInput::Pickup)
            .await
            .unwrap();
        seen(ann, 100).await;
    }
}
