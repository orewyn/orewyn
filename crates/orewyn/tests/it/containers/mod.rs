//! Screens with slots: chests, crafting grids, the furnace and the stations, as a client sees
//! them.

mod blocked;
mod bundles;
mod chests;
pub(crate) mod enchanting;
mod experience;
mod map_drawing;
pub(crate) mod maps;
mod menu_slots;
mod plugins;
mod safety;
mod station_events;
mod stations;

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common::building::joined;
use crate::common::inventory::Player;
use crate::common::logs::lines;

/// The block of the floor on which a test places the block that it opens, and that block.
const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

async fn survivor(instance: &Instance, name: &str) -> Player {
    Player::new(joined(instance, name).await)
}

/// Gives Ann the items, such as `stone 10`, one after the other.
async fn give(instance: &Instance, ann: &mut Player, items: &[&str]) {
    for item in items {
        scene::stack(instance, "Ann", item);
        ann.wait(300).await;
    }
}

/// Places what the player holds on the floor and opens it with the last slot of the hotbar.
async fn place_and_open(player: &mut Player) {
    player.use_on(FLOOR).await;
    player.client.select_slot(8).await.unwrap();
    player.use_on(PLACED).await;
}

/// Walks the player around [`PLACED`], clear of the block, until `done`. A drop lies a random
/// way off where its block stood, so it can be out of reach from any one spot.
async fn collect(player: &mut Player, done: impl Fn(&Player) -> bool) {
    let corners = [[1.5, -0.5], [1.5, 1.5], [3.5, 1.5], [3.5, -0.5]];
    let deadline = clock::now() + Duration::from_secs(30);
    for [x, z] in corners.into_iter().cycle() {
        player.client.move_to(x, 63.0, z).await.unwrap();
        player.wait(500).await;
        if done(player) {
            return;
        }
        assert!(clock::now() < deadline, "{:#?}", lines());
    }
}
