//! A plugin that claims the minecarts moves them, and the core moves none: `test:minecarts`
//! rides the carts over gold and leaves the others
//! ([ADR-4072](../../../../../docs/adr/ADR-4072-a-plugin-moves-the-minecarts.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, start_plugins, state_of, world};
use crate::common::holds::until_holds;
use crate::common::plugins::{self, Dir};
use crate::common::scene;
use crate::common::worlds::{no_others_for, others_until};

/// An instance with the plugin, gold under the rails from x = 2 to x = 6, and Ann in it.
async fn start() -> (Dir, Instance, TestClient) {
    let dir = scene::add(plugins::package_of("orewyn_test_minecarts"));
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let ann = joined(&instance, "Ann").await;
    scene::fill(&instance, [2, 62, 2], [6, 62, 2], "gold_block");
    (dir, instance, ann)
}

/// The cart that appears after `/cart`, and what the client saw with it.
async fn summon(ann: &mut TestClient, kind: &str, x: i32) -> i32 {
    ann.command(&format!("cart {kind} {x}")).await.unwrap();
    let cart = |o: &Other| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    };
    let got = others_until(ann, |got| got.iter().any(|o| cart(o).is_some())).await;
    got.iter().find_map(cart).unwrap()
}

/// Whether one of `got` says that `cart` is at least at `x`.
fn reached(got: &[Other], cart: i32, x: f64) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Moved { id, position, .. } if *id == cart && position.0 >= x))
}

#[tokio::test]
async fn clients_see_the_moves_of_the_plugin_and_detector_rails_feel_them() {
    let (_dir, instance, mut ann) = start().await;
    for x in 2..=8 {
        let rail = if x == 5 { "detector_rail" } else { "rail" };
        scene::block(&instance, [x, 63, 2], &format!("{rail}[shape=east_west]"));
    }
    let pressed = state_of("detector_rail[powered=true,shape=east_west]");
    let cart = summon(&mut ann, "minecart", 2).await;
    // The moves come with the rail that the cart presses on its way.
    others_until(&mut ann, |got| reached(got, cart, 5.0)).await;
    until_holds(&mut ann, |c| c.block_at(5, 63, 2) == pressed).await;
    until_holds(&mut ann, |c| c.block_at(5, 63, 2) != pressed).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_core_moves_no_claimed_cart() {
    let (_dir, instance, mut ann) = start().await;
    // A slope over stone, down which the core would roll a cart.
    scene::block(&instance, [9, 63, 2], "stone");
    scene::block(&instance, [9, 64, 2], "rail[shape=ascending_west]");
    scene::block(&instance, [10, 63, 2], "rail[shape=east_west]");
    ann.command("cart minecart 9").await.unwrap();
    others_until(&mut ann, |got| {
        got.iter().any(|o| matches!(o, Other::Spawned { .. }))
    })
    .await;
    let moved = |o: &Other| matches!(o, Other::Moved { .. });
    no_others_for(&mut ann, 2_000, moved).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_activator_rail_still_lights_a_tnt_cart_that_the_plugin_moves() {
    let (_dir, instance, mut ann) = start().await;
    for x in 2..=8 {
        scene::block(&instance, [x, 63, 2], "rail[shape=east_west]");
    }
    scene::block(
        &instance,
        [6, 63, 2],
        "activator_rail[powered=true,shape=east_west]",
    );
    scene::block(&instance, [6, 63, 3], "redstone_block");
    let cart = summon(&mut ann, "tnt_minecart", 2).await;
    // The explosion takes the cart away.
    others_until(&mut ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&cart)))
    })
    .await;
    instance.shutdown().await;
}
