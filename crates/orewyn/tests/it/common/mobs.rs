//! What clients see of mobs and of what they drop.

use super::scene;
use crate::common::clock;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::ItemStack;
use orewyn::tools::testclient::{Other, TestClient};

use super::movement::PATIENCE;
use super::worlds::{entity_kind, join, others_until};
use super::{logs, plugins, scene};

/// The metadata index of a dropped item's stack.
const STACK: u8 = 8;

/// The stack that each new item entity showed first. A later count of 2 is two that merged.
pub fn dropped(of: &[Other]) -> Vec<i32> {
    dropped_stacks(of)
        .into_iter()
        .map(|(item, _)| item)
        .collect()
}

/// [`dropped`] with how many items each stack held.
pub fn dropped_stacks(of: &[Other]) -> Vec<(i32, i32)> {
    let stack = |wanted: i32| {
        of.iter().find_map(|o| match o {
            Other::Described { id, values } if *id == wanted => {
                values.iter().find_map(|v| match v {
                    (
                        STACK,
                        EntityDataValue::ItemStack {
                            value: ItemStack::Stack { item, count, .. },
                        },
                    ) => Some((item.0, count.0)),
                    _ => None,
                })
            }
            _ => None,
        })
    };
    let kind_of_items = entity_kind("item");
    of.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == kind_of_items => stack(*id),
            _ => None,
        })
        .collect()
}

/// The byte that `of` says the entity has now at `index`.
pub fn byte(of: &[Other], entity: i32, index: u8) -> Option<i8> {
    of.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == entity => values.iter().find_map(|v| match v {
            (i, EntityDataValue::Byte { value }) if *i == index => Some(*value),
            _ => None,
        }),
        _ => None,
    })
}

pub fn spawned(of: &[Other], kind: &str) -> usize {
    let wanted = entity_kind(kind);
    of.iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == wanted))
        .count()
}

/// How many entities of the type `kind` the client shows now.
pub fn shown(client: &TestClient, kind: &str) -> usize {
    let wanted = entity_kind(kind);
    client.entities().filter(|e| e.kind == wanted).count()
}

/// Whether `of` saw the entity go.
pub fn removed(of: &[Other], entity: i32) -> bool {
    of.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&entity)))
}

/// The riders of `vehicle` that the client heard of last.
pub fn riders(got: &[Other], vehicle: i32) -> Option<&[i32]> {
    got.iter().rev().find_map(|o| match o {
        Other::Passengers { vehicle: v, riders } if *v == vehicle => Some(riders.as_slice()),
        _ => None,
    })
}

/// A flat survival world whose mobs `test:herd` provides, and Ann in it.
pub async fn herd_world() -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
                  generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
                  spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// The health that a viewer was last told a mob has.
pub fn health_of(seen: &[Other], of: i32) -> Option<f32> {
    /// The metadata index of health.
    const HEALTH: u8 = 9;
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { id, values } if *id == of => Some(values),
        _ => None,
    });
    let mut health = values.flatten().filter_map(|(index, value)| match value {
        EntityDataValue::Float { value } if *index == HEALTH => Some(*value),
        _ => None,
    });
    health.next_back()
}

/// Waits until the log has a line with each of `parts`.
pub async fn logged(client: &mut TestClient, parts: &[&str]) {
    others_until(client, |_| logs::has_line(parts)).await;
}

/// Sends Ann to the drops until she holds the one diamond among what she picked up, which the
/// scene plugin takes from her.
pub async fn finds_the_diamond(instance: &Instance, ann: &mut TestClient) {
    let found = ["Removed 1 item(s)"];
    let deadline = clock::now() + PATIENCE;
    while !logs::has_line(&found) {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        scene::meet(instance, "Ann", "@e[type=item,limit=1]");
        ann.others_for(Duration::from_millis(600)).await.unwrap();
        scene::take(instance, "Ann", "minecraft:diamond");
        ann.others_for(Duration::from_millis(400)).await.unwrap();
    }
}
