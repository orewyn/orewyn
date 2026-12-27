//! A player uses a spawn egg on a block or on water (issue #1436).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, DataComponent, InteractionHand};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{HOTBAR, item, joined, start, world};
use crate::common::worlds::entity_kind;
use crate::dispensed_data::named_bella;
use crate::saved_looks::described;

async fn arena(mode: &str) -> (Instance, TestClient) {
    let config = world(mode, 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    instance.command("gamerule spawn_mobs false");
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    (instance, ann)
}

async fn got(client: &mut TestClient) -> Vec<Other> {
    client
        .others_for(Duration::from_millis(1_000))
        .await
        .unwrap()
}

/// The ID and position of each entity of a type that appeared.
fn appeared(of: &[Other], name: &str) -> Vec<(i32, (f64, f64, f64))> {
    let wanted = entity_kind(name);
    let spawned = of.iter().filter_map(|o| match o {
        Other::Spawned {
            id, kind, position, ..
        } if *kind == wanted => Some((*id, *position)),
        _ => None,
    });
    spawned.collect()
}

#[tokio::test]
async fn an_egg_on_a_block_puts_its_named_mob_beside_it_and_survival_takes_the_egg() {
    let (instance, mut ann) = arena("creative").await;
    let value = TextComponent::from_nbt(Nbt::String("Bella".into())).unwrap();
    let named = vec![DataComponent::CustomName { value }];
    ann.set_creative_stack(HOTBAR, item("pig_spawn_egg"), 1, named)
        .await
        .unwrap();
    got(&mut ann).await;
    instance.command("gamemode survival Ann");
    got(&mut ann).await;
    ann.use_item_on([2, 62, 0], BlockFace::Up, 1).await.unwrap();
    let seen = got(&mut ann).await;
    let pigs = appeared(&seen, "pig");
    assert_eq!(pigs.len(), 1, "{seen:#?}");
    let (id, position) = pigs[0];
    assert_eq!(position, (2.5, 63.0, 0.5));
    let data = described(&seen, id);
    assert!(data.iter().any(named_bella), "{data:?}");
    ann.use_item_on([2, 62, 0], BlockFace::Up, 2).await.unwrap();
    let seen = got(&mut ann).await;
    assert!(
        appeared(&seen, "pig").is_empty(),
        "the egg is gone: {seen:#?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_egg_used_on_a_side_or_on_water_puts_its_mob_there() {
    let (instance, mut ann) = arena("creative").await;
    instance.command("setblock 3 63 0 stone");
    instance.command("give Ann cow_spawn_egg");
    got(&mut ann).await;
    ann.use_item_on([3, 63, 0], BlockFace::West, 1)
        .await
        .unwrap();
    let seen = got(&mut ann).await;
    let cows = appeared(&seen, "cow");
    assert_eq!(cows.len(), 1, "{seen:#?}");
    assert_eq!(cows[0].1, (2.5, 63.0, 0.5));
    instance.command("clear Ann");
    instance.command("setblock 0 63 2 water");
    instance.command("give Ann cod_spawn_egg");
    got(&mut ann).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 22.0), 2)
        .await
        .unwrap();
    let seen = got(&mut ann).await;
    let cod = appeared(&seen, "cod");
    assert_eq!(cod.len(), 1, "{seen:#?}");
    // It swims from the tick it appears in.
    let (x, y, z) = cod[0].1;
    assert!(
        (x, z) == (0.5, 2.5) && (y - 63.0).abs() < 0.1,
        "{x} {y} {z}"
    );
    instance.shutdown().await;
}
