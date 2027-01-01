//! What a player does with entities and projectiles: plugins hear each act, stop it and change
//! what comes of it (issue #1601).

use crate::common::scene;
mod blasted;
mod fish;
mod mobs;
mod placed;
mod shoot;
mod unprompted;

use crate::common::clock;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common;
use common::building::{joined, start_plugins, with_mobs, world};
use common::inventory::Player;
use common::plugins;

/// The test package with only the plugin `id` on.
fn only(id: &str) -> plugins::Dir {
    let all = [
        "test:entity-acts-stop",
        "test:entity-acts-see",
        "test:entity-acts-change",
        "test:entity-acts-slack",
        "test:entity-acts-keep",
        "test:entity-acts-guard",
    ];
    let dir = scene::add(plugins::package_of("orewyn_test_entity_acts"));
    all.iter().fold(dir, |d, one| d.toggle(one, *one == id))
}

/// A survival world with physics, which mobs need to be led, and only the plugin `id`.
async fn instance_with(id: &str) -> (Instance, plugins::Dir) {
    let dir = only(id);
    let extra = with_mobs(&world("survival", 0.5, None));
    common::logs::capture();
    let instance = start_plugins(&dir, &extra).await;
    (instance, dir)
}

/// A player who stands at `x`, in chunks that are loaded: commands and uses fail before that.
async fn player(instance: &Instance, name: &str, x: f64) -> Player {
    let mut client = joined(instance, name).await;
    client.move_to(x, 63.0, 0.5).await.unwrap();
    let mut player = Player::new(client);
    player.synced().await;
    player
}

/// Reads until the player is told each of `wanted`, which may come at once, and returns all
/// that the player was told by then.
async fn told(player: &mut Player, wanted: &[&str]) -> Vec<String> {
    let deadline = clock::now() + Duration::from_secs(60);
    let mut heard = Vec::new();
    while !wanted.iter().all(|w| heard.iter().any(|m| m == w)) {
        assert!(clock::now() < deadline, "no {wanted:?} in {heard:?}");
        heard.extend(player.wait(100).await);
    }
    heard
}
