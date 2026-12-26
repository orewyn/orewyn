//! What a player does with entities and projectiles: plugins hear each act, stop it and change
//! what comes of it (issue #1601).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod fish;
mod mobs;
mod placed;
mod shoot;

use std::time::{Duration, Instant};

use orewyn::instance::Instance;

use crate::common;
use common::building::{providers, world};
use common::inventory::Player;
use common::plugins;
use common::worlds::join;

/// The test package with only the plugin `id` on.
fn only(id: &str) -> plugins::Dir {
    let all = [
        "test:entity-acts-stop",
        "test:entity-acts-see",
        "test:entity-acts-change",
        "test:entity-acts-slack",
        "test:entity-acts-keep",
    ];
    let dir = plugins::package_of("orewyn_test_entity_acts");
    all.iter().fold(dir, |d, one| d.toggle(one, *one == id))
}

/// A survival world with physics, which mobs need to be led, and only the plugin `id`.
async fn instance_with(id: &str) -> (Instance, plugins::Dir) {
    let dir = only(id);
    let physics = "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator";
    let extra = world("survival", 0.5, None).replace("generator", physics);
    let config = plugins::config(&dir, &extra);
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    (instance, dir)
}

/// A player who stands at `x`.
async fn player(instance: &Instance, name: &str, x: f64) -> Player {
    let (mut client, _) = join(instance, name).await;
    client.move_to(x, 63.0, 0.5).await.unwrap();
    let mut player = Player::new(client);
    player.wait(500).await;
    player
}

/// Reads until the player is told each of `wanted`, which may come at once.
async fn told(player: &mut Player, wanted: &[&str]) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut heard = Vec::new();
    while !wanted.iter().all(|w| heard.iter().any(|m| m == w)) {
        assert!(Instant::now() < deadline, "no {wanted:?} in {heard:?}");
        heard.extend(player.wait(100).await);
    }
}
