//! A plugin seats players and mobs on a minecart and a boat, and clients see the riders
//! (ADR-0818).

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::common::building::{HOTBAR, item, start_plugins};
use crate::common::plugins;
use crate::common::scene;
use crate::common::worlds::join;
use crate::mobs_hurt::{config, next, spawned};
use crate::plugins::any_mount::{carries, enter, hears, summon};

#[tokio::test]
async fn clients_see_what_a_plugin_seats_on_a_minecart_and_a_boat() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, ann_own) = enter(&instance, "Ann").await;
    // Ann places the boat from her creative inventory later.
    scene::gamemode(&instance, "Ann", "creative");
    instance.command("cart");
    let seen = next(&mut ann, |s| !spawned(s, "minecart").is_empty()).await;
    let cart = spawned(&seen, "minecart")[0];
    let pig = summon(&instance, &mut ann, "pig", -2.5).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let bob_at_ann = next(&mut ann, |s| !spawned(s, "player").is_empty()).await;
    let bob_id = spawned(&bob_at_ann, "player")[0];
    let at_bob = next(&mut bob, |s| {
        !spawned(s, "minecart").is_empty() && !spawned(s, "player").is_empty()
    })
    .await;
    let (cart_at_bob, ann_at_bob) = (
        spawned(&at_bob, "minecart")[0],
        spawned(&at_bob, "player")[0],
    );

    // A player on the cart, then a mob beside it. Both clients hear it.
    carries(&instance, &mut ann, "board Ann minecart", cart, &[ann_own]).await;
    hears(&mut bob, "Bob hears of Ann", cart_at_bob, &[ann_at_bob]).await;
    let both = [ann_own, pig];
    let pig_too = "board @e[type=pig] minecart";
    carries(&instance, &mut ann, pig_too, cart, &both).await;
    carries(&instance, &mut ann, "any dismount Ann", cart, &[pig]).await;
    carries(&instance, &mut ann, "any dismount @e[type=pig]", cart, &[]).await;

    // A boat. The pig would get into it by itself, so it goes, and an armour stand, which
    // does not, is what sits there before Bob.
    instance.command("any remove @e[type=pig]");
    let stand = summon(&instance, &mut ann, "armor_stand", -3.5).await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    // West of her, away from the cart.
    ann.use_item(InteractionHand::MainHand, (90.0, 45.0), 1)
        .await
        .unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "oak_boat").is_empty()).await;
    let boat = spawned(&seen, "oak_boat")[0];
    let first = "board @e[type=armor_stand] oak_boat";
    carries(&instance, &mut ann, first, boat, &[stand]).await;
    // The player that gets on steers, so it is first.
    let second = "board Bob oak_boat";
    carries(&instance, &mut ann, second, boat, &[bob_id, stand]).await;
    carries(&instance, &mut ann, "any dismount Bob", boat, &[stand]).await;
    instance.shutdown().await;
}
