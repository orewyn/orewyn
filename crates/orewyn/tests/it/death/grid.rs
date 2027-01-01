//! What lies in the crafting grid of a player who dies.

use super::{fight_in, lies};
use crate::common::beds::died;
use crate::common::building::{item, world};
use crate::common::inventory::{Player, some};
use crate::common::recipes;
use crate::common::scene;
use crate::common::worlds::{nothing_for, seen_until};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_death_with_a_full_crafting_grid_drops_no_result() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let mut f = fight_in(&config, &[]).await;
    scene::clear(&f.instance, "Bob");
    scene::stack(&f.instance, "Bob", "oak_log");
    let mut bob = Player::new(f.bob);
    bob.until(|p| p.own.at(36) == some("oak_log", 1)).await;
    // The log goes from the hotbar into the grid, which shows four planks.
    bob.pick(36).await;
    bob.pick(1).await;
    bob.until(|p| p.own.total(item("oak_planks")) == 4).await;
    assert_eq!(bob.own.total(item("oak_planks")), 4, "{:?}", bob.own);
    f.bob = bob.client;
    f.kill(died).await;
    let log = |got: &[Seen]| got.iter().any(|s| lies(s, "oak_log"));
    let got = seen_until(&mut f.ann, |_, got| log(got)).await;
    assert!(!got.iter().any(|s| lies(s, "oak_planks")), "{got:?}");
    nothing_for(&mut f.ann, 500, |s| lies(s, "oak_planks")).await;
    f.instance.shutdown().await;
}
