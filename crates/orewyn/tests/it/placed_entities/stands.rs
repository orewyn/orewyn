//! Armour stands fall, swap a piece by the height of the click, keep the data and name of their
//! item, and break by hand, shot and blast, as in vanilla (issue #2868).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, ItemStack};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{item, joined, world};
use crate::common::clock::{InGame, hurry};
use crate::common::inventory::Player;
use crate::common::mobs::{dropped, removed, spawned};
use crate::common::scene as arranged;
use crate::common::worlds::{entity_kind, others_until, stays, watch};

const HAND: InteractionHand = InteractionHand::MainHand;

pub(super) struct Scene {
    pub(super) instance: Instance,
    pub(super) ann: Player,
    pub(super) bob: Player,
    stand: i32,
}

/// Gives Ann `name`, which may have components.
async fn give(instance: &Instance, ann: &mut Player, name: &str) {
    let plain = name.split('[').next().unwrap_or(name);
    arranged::give(instance, "Ann", name, 1);
    ann.until(|a| a.own.total(item(plain)) == 1).await;
}

/// A stand of `given` that Ann puts on a stone at y = 63, which Bob sees appear.
async fn scene(given: &str) -> (Scene, Vec<Other>) {
    hurry();
    let instance = arranged::start(&world("survival", 0.5, None), "stone").await;
    scene_on(instance, given).await
}

/// [`scene`] on an instance that has started.
pub(super) async fn scene_on(instance: Instance, given: &str) -> (Scene, Vec<Other>) {
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    arranged::block(&instance, [0, 63, 2], "stone");
    give(&instance, &mut ann, given).await;
    ann.client
        .use_item_on([0, 63, 2], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = others_until(&mut bob.client, |got| spawned(got, "armor_stand") > 0).await;
    ann.until(|a| a.own.total(item("armor_stand")) == 0).await;
    let kind = entity_kind("armor_stand");
    let stand = got.iter().find_map(|o| match o {
        Other::Spawned { id, kind: of, .. } if *of == kind => Some(*id),
        _ => None,
    });
    let stand = stand.expect("a stand");
    let scene = Scene {
        instance,
        ann,
        bob,
        stand,
    };
    (scene, got)
}

/// The height of the stand that the client shows.
fn height(client: &TestClient) -> Option<f64> {
    let kind = entity_kind("armor_stand");
    client
        .entities()
        .find(|e| e.kind == kind)
        .map(|e| e.position.1)
}

/// Gives Ann `name` and puts it on the stand, then waits until it has left her hand.
async fn dress(s: &mut Scene, name: &str) {
    give(&s.instance, &mut s.ann, name).await;
    s.ann.client.use_entity(s.stand, HAND).await.unwrap();
    s.ann.until(|a| a.own.total(item(name)) == 0).await;
}

/// Uses the stand with an empty hand, `height` above its feet, and waits for `name`.
async fn take(s: &mut Scene, height: f64, name: &str) {
    let client = &mut s.ann.client;
    client.use_entity_at(s.stand, HAND, height).await.unwrap();
    s.ann.until(|a| a.own.total(item(name)) == 1).await;
}

#[tokio::test]
async fn a_hand_swaps_the_piece_that_the_click_is_on() {
    let (mut s, _) = scene("armor_stand").await;
    dress(&mut s, "iron_boots").await;
    dress(&mut s, "iron_helmet").await;
    // A helmet in the hand changes places with the one that is worn.
    give(&s.instance, &mut s.ann, "golden_helmet").await;
    s.ann.client.use_entity(s.stand, HAND).await.unwrap();
    s.ann
        .until(|a| a.own.total(item("iron_helmet")) == 1 && a.own.total(item("golden_helmet")) == 0)
        .await;
    arranged::clear(&s.instance, "Ann");
    s.ann.until(|a| a.own.total(item("iron_helmet")) == 0).await;
    take(&mut s, 0.2, "iron_boots").await;
    arranged::clear(&s.instance, "Ann");
    s.ann.until(|a| a.own.total(item("iron_boots")) == 0).await;
    take(&mut s, 1.8, "golden_helmet").await;
    s.instance.shutdown().await;
}

#[tokio::test]
async fn it_falls_when_the_block_under_it_goes() {
    let (mut s, _) = scene("armor_stand").await;
    arranged::block(&s.instance, [0, 63, 2], "air");
    let landed = |c: &TestClient| height(c).is_some_and(|y| (y - 63.0).abs() < 0.01);
    for _ in 0..100 {
        if landed(&s.bob.client) {
            break;
        }
        let time = std::time::Duration::from_millis(100);
        s.bob.client.others_in(time).await.unwrap();
    }
    assert!(landed(&s.bob.client), "{:?}", height(&s.bob.client));
    s.instance.shutdown().await;
}

#[tokio::test]
async fn the_second_hit_in_a_row_breaks_it_into_its_item_and_gear() {
    let (mut s, _) = scene("armor_stand").await;
    dress(&mut s, "iron_helmet").await;
    s.ann.client.attack(s.stand).await.unwrap();
    // More than five ticks: the next hit is a first one again.
    stays(&mut s.bob.client, 600, |c| height(c).is_some()).await;
    s.ann.client.attack(s.stand).await.unwrap();
    s.ann.client.attack(s.stand).await.unwrap();
    let stand = s.stand;
    let got = watch(&s.instance, &mut s.bob.client, |got| removed(got, stand)).await;
    let mut found = dropped(&got);
    let mut wanted = vec![item("armor_stand"), item("iron_helmet")];
    found.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{got:?}");
    s.instance.shutdown().await;
}

#[tokio::test]
async fn an_explosion_leaves_only_what_it_wore() {
    let (mut s, _) = scene("armor_stand").await;
    dress(&mut s, "iron_helmet").await;
    arranged::teleport(&s.instance, "Ann", [0.5, 63.0, -9.5]);
    arranged::block(&s.instance, [2, 64, 2], "tnt");
    arranged::block(&s.instance, [2, 65, 2], "redstone_block");
    let stand = s.stand;
    let got = watch(&s.instance, &mut s.bob.client, |got| removed(got, stand)).await;
    let found = dropped(&got);
    assert!(found.contains(&item("iron_helmet")), "{got:?}");
    assert!(!found.contains(&item("armor_stand")), "{got:?}");
    s.instance.shutdown().await;
}

/// Has a dispenser before the stand shoot one `name` at it.
fn shoot(instance: &Instance, name: &str) {
    arranged::block(instance, [0, 64, -1], "air");
    let dispenser =
        format!("dispenser[facing=south]{{Items:[{{Slot:0b,id:\"minecraft:{name}\",count:1}}]}}");
    arranged::block(instance, [0, 64, 0], &dispenser);
    arranged::block(instance, [0, 64, -1], "redstone_block");
}

#[tokio::test]
async fn an_arrow_breaks_it_and_a_snowball_does_not() {
    let (mut s, _) = scene("armor_stand").await;
    arranged::teleport(&s.instance, "Ann", [3.5, 63.0, -3.5]);
    shoot(&s.instance, "snowball");
    stays(&mut s.bob.client, 1000, |c| height(c).is_some()).await;
    shoot(&s.instance, "arrow");
    let stand = s.stand;
    let got = watch(&s.instance, &mut s.bob.client, |got| removed(got, stand)).await;
    assert!(dropped(&got).contains(&item("armor_stand")), "{got:?}");
    s.instance.shutdown().await;
}

/// Whether the client was told of an item stack with the custom name `name`.
pub(super) fn drops_named(got: &[Other], name: &str) -> bool {
    let name = TextComponent::from_nbt(Nbt::String(name.into())).unwrap();
    let name = DataComponent::CustomName { value: name };
    got.iter().any(|o| {
        matches!(o, Other::Described { values, .. } if values.iter().any(|(_, v)| matches!(v,
            EntityDataValue::ItemStack { value: ItemStack::Stack { components, .. } }
                if components.changes.added.contains(&name))))
    })
}

#[tokio::test]
async fn it_takes_the_data_and_name_of_its_item_and_of_a_name_tag() {
    let given = "armor_stand[custom_name=\"Post\",entity_data={id:\"minecraft:armor_stand\",\
                 Small:1b,ShowArms:1b}]";
    let (mut s, spawn) = scene(given).await;
    let flags = |got: &[Other]| {
        got.iter().any(|o| {
            matches!(o, Other::Described { values, .. } if values
                .contains(&(15, EntityDataValue::Byte { value: 0x05 })))
        })
    };
    assert!(flags(&spawn), "{spawn:?}");
    give(&s.instance, &mut s.ann, "name_tag[custom_name=\"Pole\"]").await;
    s.ann.client.use_entity(s.stand, HAND).await.unwrap();
    s.ann.until(|a| a.own.total(item("name_tag")) == 0).await;
    s.ann.client.attack(s.stand).await.unwrap();
    s.ann.client.attack(s.stand).await.unwrap();
    let got = others_until(&mut s.bob.client, |got| drops_named(got, "Pole")).await;
    assert!(drops_named(&got, "Pole"), "{got:?}");
    s.instance.shutdown().await;
}
