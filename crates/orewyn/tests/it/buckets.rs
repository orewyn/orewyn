//! A water bucket takes a fish, an axolotl or a tadpole up, and lets the same one out again.

use crate::common::clock::InGame;
use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, DyeColor, InteractionHand};
use orewyn::protocol::{Nbt, TextComponent, VarInt};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{HOTBAR, inventory, item, joined, start, world};
use common::worlds::{entity_kind, seen_until};

/// The inventory slot of the first hotbar slot.
const HELD: usize = 36;

async fn ann(mode: &str) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Everything seen of entities until `done` finds what it looks for.
async fn others<T>(client: &mut TestClient, done: impl Fn(&[Other]) -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut all = Vec::new();
    loop {
        if let Some(found) = done(&all) {
            return found;
        }
        assert!(Instant::now() < deadline, "{all:#?}");
        all.extend(client.others_in(Duration::from_millis(100)).await.unwrap());
    }
}

/// The ID of the next entity of `kind` that appears.
async fn appeared(client: &mut TestClient, kind: &str) -> i32 {
    let wanted = entity_kind(kind);
    others(client, |seen| {
        seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    })
    .await
}

/// Uses the water bucket in the hand on `entity`; what is seen until `done`.
async fn scoop(client: &mut TestClient, entity: i32, done: impl Fn(&[Seen]) -> bool) -> Vec<Seen> {
    client
        .use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
    seen_until(client, |_, got| done(got)).await
}

fn holds(got: &[Seen], bucket: &str) -> bool {
    let held = inventory(got).and_then(|s| s.at(HELD));
    held.is_some_and(|s| s.item == item(bucket))
}

fn filled(seen: &Seen) -> bool {
    matches!(seen, Seen::PlayedSound { name, .. } if name == "minecraft:item.bucket.fill_fish")
}

#[tokio::test]
async fn a_water_bucket_takes_each_of_them_up() {
    let (instance, mut ann) = ann("creative").await;
    ann.set_creative_slot(HOTBAR, item("water_bucket"))
        .await
        .unwrap();
    let kinds = [
        "cod",
        "salmon",
        "pufferfish",
        "tropical_fish",
        "axolotl",
        "tadpole",
    ];
    for kind in kinds {
        instance.command(&format!("summon {kind} 1.5 63 0.5"));
        let id = appeared(&mut ann, kind).await;
        ann.use_entity(id, InteractionHand::MainHand).await.unwrap();
        others(&mut ann, |seen| {
            let gone = seen
                .iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)));
            gone.then_some(())
        })
        .await;
    }
    // In creative mode the water stays in the hand, and the buckets are added.
    ann.set_creative_slot(HOTBAR + 8, item("stone"))
        .await
        .unwrap();
    instance.command("give Ann stone");
    // The given stone shows the inventory as it is after every catch.
    let got = seen_until(&mut ann, |_, got| {
        inventory(got).is_some_and(|s| s.total(item("stone")) > 0)
    })
    .await;
    let screen = inventory(&got).unwrap();
    assert_eq!(screen.total(item("water_bucket")), 1, "{screen:?}");
    for kind in kinds {
        let bucket = item(&format!("{kind}_bucket"));
        assert_eq!(screen.total(bucket), 1, "{kind}: {screen:?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn in_survival_the_water_bucket_becomes_the_cod_bucket_with_a_sound() {
    let (instance, mut ann) = ann("survival").await;
    instance.command("give Ann water_bucket");
    instance.command("summon cod 1.5 63 0.5");
    let cod = appeared(&mut ann, "cod").await;
    let got = scoop(&mut ann, cod, |got| {
        holds(got, "cod_bucket") && got.iter().any(filled)
    })
    .await;
    let screen = inventory(&got).unwrap();
    assert_eq!(screen.at(HELD).map(|s| s.item), Some(item("cod_bucket")));
    assert_eq!(screen.total(item("water_bucket")), 0, "{screen:?}");
    assert!(got.iter().any(filled), "{got:#?}");
    instance.shutdown().await;
}

/// Lets the mob of `bucket` out with `looks`, and takes it up again. Returns what clients
/// saw of it and the components of the new bucket.
async fn round_trip(bucket: &str, kind: &str, looks: Vec<DataComponent>) -> (String, String) {
    let (instance, mut ann) = ann("creative").await;
    // The water goes against the block above the player's head, and the mob with it.
    instance.command("setblock 0 66 0 stone");
    ann.set_creative_stack(HOTBAR, item(bucket), 1, looks)
        .await
        .unwrap();
    ann.look(0.0, -75.0).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (0.0, -75.0), 1)
        .await
        .unwrap();
    let wanted = entity_kind(kind);
    let (id, data) = others(&mut ann, |seen| {
        let id = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })?;
        let data = seen.iter().find_map(|o| match o {
            Other::Described { id: of, values } if *of == id => Some(format!("{values:?}")),
            _ => None,
        })?;
        Some((id, data))
    })
    .await;
    ann.set_creative_slot(HOTBAR, item("water_bucket"))
        .await
        .unwrap();
    // The water stays in the hand in creative mode, and the bucket is added.
    let got = scoop(&mut ann, id, |got| {
        let added = inventory(got).is_some_and(|s| s.total(item(bucket)) == 1);
        holds(got, "water_bucket") && added
    })
    .await;
    let screen = inventory(&got).unwrap();
    let new = screen.total(item(bucket));
    assert_eq!(new, 1, "{screen:?}");
    let components = format!("{:?}", screen.components);
    instance.shutdown().await;
    (data, components)
}

fn kept(components: &str, looks: &[DataComponent]) {
    for look in looks {
        // The components of a slot are their debug text, quoted once more.
        let look = format!("{look:?}");
        let quoted = format!("{look:?}");
        let quoted = &quoted[1..quoted.len() - 1];
        assert!(components.contains(quoted), "{look} is not in {components}");
    }
}

fn name(of: &str) -> DataComponent {
    let value = TextComponent::from_nbt(Nbt::String(of.into())).unwrap();
    DataComponent::CustomName { value }
}

#[tokio::test]
async fn a_tropical_fish_keeps_its_name_pattern_and_colours() {
    let looks = vec![
        name("Nemo"),
        // Stripey: the second pattern of the large body.
        DataComponent::TropicalFishPattern {
            value: VarInt(0x101),
        },
        DataComponent::TropicalFishBaseColor {
            value: DyeColor::Orange,
        },
        DataComponent::TropicalFishPatternColor {
            value: DyeColor::Blue,
        },
    ];
    let (data, components) =
        round_trip("tropical_fish_bucket", "tropical_fish", looks.clone()).await;
    assert!(data.contains("Nemo"), "{data}");
    let variant = 0x101 | 1 << 16 | 11 << 24;
    assert!(data.contains(&variant.to_string()), "{data}");
    kept(&components, &looks);
}

#[tokio::test]
async fn an_axolotl_keeps_its_colour() {
    // Cyan.
    let looks = vec![DataComponent::AxolotlVariant { value: VarInt(3) }];
    let (data, components) = round_trip("axolotl_bucket", "axolotl", looks.clone()).await;
    assert!(data.contains("18, Int"), "{data}");
    kept(&components, &looks);
}

#[tokio::test]
async fn a_salmon_keeps_its_size() {
    // Large.
    let looks = vec![DataComponent::SalmonSize { value: VarInt(2) }];
    let (_, components) = round_trip("salmon_bucket", "salmon", looks.clone()).await;
    kept(&components, &looks);
}

#[tokio::test]
async fn a_dispenser_lets_a_named_cod_out() {
    let (instance, mut ann) = ann("creative").await;
    instance.command(concat!(
        "setblock 2 63 0 dispenser[facing=up]{Items:[{Slot:0b,id:\"minecraft:cod_bucket\",",
        "count:1,components:{\"minecraft:custom_name\":\"Nemo\"}}]}"
    ));
    instance.command("setblock 3 63 0 redstone_block");
    let cod = entity_kind("cod");
    others(&mut ann, |seen| {
        let id = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == cod => Some(*id),
            _ => None,
        })?;
        seen.iter()
            .any(|o| {
                matches!(o, Other::Described { id: of, values }
                    if *of == id && format!("{values:?}").contains("Nemo"))
            })
            .then_some(())
    })
    .await;
    instance.shutdown().await;
}
