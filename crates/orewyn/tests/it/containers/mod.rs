//! Screens with slots: chests, crafting grids, the furnace and the stations, as a client sees
//! them.

mod anvil;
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

use orewyn::instance::Instance;

use crate::common::building::joined;
use crate::common::inventory::Player;

/// The block of the floor on which a test places the block that it opens, and that block.
const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

async fn survivor(instance: &Instance, name: &str) -> Player {
    Player::new(joined(instance, name).await)
}

/// Places what the player holds on the floor and opens it with the last slot of the hotbar.
async fn place_and_open(player: &mut Player) {
    player.use_on(FLOOR).await;
    player.client.select_slot(8).await.unwrap();
    player.use_on(PLACED).await;
}
