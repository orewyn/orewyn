//! What a bolt does to the mobs and things around it, as clients see it.

use crate::common::clock;
use crate::common::clock::InGame;
use std::collections::BTreeMap;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue};
use orewyn::tools::testclient::{Fought, Other, TestClient};
use serde_json::Value;

use super::struck::{BOLT, bolt, moved, stage};
use super::{cases, list};
use crate::common::building::{HOTBAR, item, joined, passes, registry_id};
use crate::common::movement::PATIENCE;
use crate::common::scene;
use crate::common::worlds::{fought_until, round_trip};

/// The kinds that a case may end with, or start from.
const KINDS: [&str; 12] = [
    "armor_stand",
    "creeper",
    "item",
    "minecart",
    "mooshroom",
    "pig",
    "skeleton",
    "skeleton_horse",
    "turtle",
    "villager",
    "witch",
    "zombified_piglin",
];
/// The ticks within which a strike has done what it does.
const STRUCK: u64 = 30;
/// The metadata of a charged creeper and of the kind of a mooshroom.
const POWERED: u8 = 17;
const MOOSHROOM_KIND: u8 = 18;

/// The living entities as a client has been told of them.
#[derive(Default)]
struct Seen {
    kinds: BTreeMap<i32, &'static str>,
    data: BTreeMap<i32, BTreeMap<u8, EntityDataValue>>,
    riders: BTreeMap<i32, Vec<i32>>,
}

impl Seen {
    async fn watch(&mut self, client: &mut TestClient, ms: u64) {
        let got = client.others_in(Duration::from_millis(ms)).await.unwrap();
        for other in got {
            match other {
                Other::Spawned { id, kind, .. } => {
                    let name = KINDS.iter().find(|n| registry_id("entity_type", n) == kind);
                    if let Some(name) = name {
                        self.kinds.insert(id, name);
                    }
                }
                Other::Described { id, values } => {
                    self.data.entry(id).or_default().extend(values);
                }
                Other::Passengers { vehicle, riders } => {
                    self.riders.insert(vehicle, riders);
                }
                Other::Removed(ids) => ids.iter().for_each(|id| {
                    self.kinds.remove(id);
                }),
                _ => {}
            }
        }
    }

    /// Watches until `done` holds, or for as long as a busy machine may take: the caller
    /// asserts what is there then.
    async fn watch_until(&mut self, client: &mut TestClient, done: impl Fn(&Self) -> bool) {
        let deadline = clock::now() + PATIENCE;
        while !done(self) && clock::now() < deadline {
            self.watch(client, 100).await;
        }
    }

    /// Each entity as the recorder tells it.
    fn told(&self) -> Vec<String> {
        let mut told: Vec<String> = self
            .kinds
            .iter()
            .map(|(id, &kind)| {
                let value = |index| self.data.get(id).and_then(|d| d.get(&index));
                let mut told = kind.to_owned();
                let charged = EntityDataValue::Boolean { value: true };
                if kind == "creeper" && value(POWERED) == Some(&charged) {
                    told.push_str(" powered");
                }
                if kind == "mooshroom" {
                    let brown = matches!(value(MOOSHROOM_KIND),
                        Some(EntityDataValue::Int { value }) if value.0 == 1);
                    told.push_str(if brown { " brown" } else { " red" });
                }
                if let Some(rider) = self.riders.get(id).and_then(|r| r.first()) {
                    told.push_str(" ridden by ");
                    told.push_str(self.kinds.get(rider).unwrap_or(&"nothing"));
                }
                told
            })
            .collect();
        told.sort();
        told
    }
}

/// Puts an entity of a case in its place.
async fn put(instance: &Instance, ann: &mut TestClient, kind: &str, [x, y, z]: [i32; 3]) {
    match kind {
        "item" => scene::item(instance, [x, y, z], "dirt"),
        "minecart" => {
            scene::block(instance, [x, y, z], "rail");
            passes(ann, [x, y, z], "rail").await;
            ann.move_to(f64::from(x) + 0.5, 63.0, 2.5).await.unwrap();
            ann.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
            ann.use_item_on([x, y, z], BlockFace::Up, 2).await.unwrap();
        }
        _ => {
            let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
            scene::summon(instance, kind, at, "");
        }
    }
}

fn expected(recorded: &Value) -> Vec<String> {
    let all = list(recorded, "entities").iter();
    all.map(|e| e.as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn mobs_and_things_take_a_strike_as_in_vanilla() {
    for (case, recorded) in cases("mobs") {
        // No mob has health yet: what a cow loses, a player is checked to lose.
        if list(&case, "entities")[0]["type"] == "cow" {
            continue;
        }
        let (instance, mut ann) = stage(&case).await;
        let mut seen = Seen::default();
        for entity in list(&case, "entities") {
            let kind = entity["type"].as_str().unwrap();
            put(&instance, &mut ann, kind, moved(&case, &entity["at"])).await;
        }
        seen.watch_until(&mut ann, |s| !s.kinds.is_empty()).await;
        assert!(
            !seen.kinds.is_empty(),
            "{}: nothing to strike",
            case["name"]
        );
        ann.move_to(0.5, 63.0, 10.5).await.unwrap();
        let stats = instance.kernel_stats();
        let end = stats.ticks() + STRUCK;
        bolt(&instance);
        // What a strike leaves as it was is told before the strike too, so the ticks of the
        // strike have to pass as well.
        let want = expected(&recorded);
        seen.watch_until(&mut ann, |s| stats.ticks() >= end && s.told() == want)
            .await;
        assert_eq!(seen.told(), want, "{}", case["name"]);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_player_loses_what_a_vanilla_mob_loses() {
    for (case, recorded) in cases("mobs") {
        let entity = &list(&case, "entities")[0];
        if entity["type"] != "cow" {
            continue;
        }
        let lost = &expected(&recorded)[0];
        let lost: f32 = lost.strip_prefix("cow lost ").unwrap().parse().unwrap();
        let (instance, _ann) = stage(&case).await;
        let mut bob = joined(&instance, "Bob").await;
        scene::gamemode(&instance, "Bob", "survival");
        let [x, _, z] = moved(&case, &entity["at"]);
        bob.move_to(f64::from(x) + 0.5, 63.0, f64::from(z) + 0.5)
            .await
            .unwrap();
        // Bob stands there when the bolt comes.
        round_trip(&mut bob, "Bob").await;
        let stats = instance.kernel_stats();
        let end = stats.ticks() + STRUCK;
        bolt(&instance);
        let hit = |f: &Fought| matches!(f, Fought::Health(_));
        let got = fought_until(&mut bob, |got| {
            stats.ticks() >= end && (lost <= 0.0 || got.iter().any(hit))
        })
        .await;
        let health = got.iter().find_map(|f| match f {
            Fought::Health(health) => Some(*health),
            _ => None,
        });
        let want = (lost > 0.0).then_some(20.0 - lost);
        assert_eq!(health, want, "{}: {got:?}", case["name"]);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_skeleton_trap_springs_as_in_vanilla() {
    let [(case, recorded)] = &*cases("trap") else {
        panic!("one trap case");
    };
    let (instance, mut ann) = stage(case).await;
    let mut seen = Seen::default();
    let [x, y, z] = BOLT;
    let trap = "{SkeletonTrap:1b}";
    let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
    scene::summon(&instance, "skeleton_horse", at, trap);
    // Twelve blocks off, the horse waits.
    ann.move_to(0.5, 63.0, 13.5).await.unwrap();
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 16;
    let waits = ["skeleton_horse"];
    seen.watch_until(&mut ann, |s| stats.ticks() >= end && s.told() == waits)
        .await;
    assert_eq!(seen.told(), ["skeleton_horse"]);
    ann.move_to(0.5, 63.0, 8.5).await.unwrap();
    let want = expected(recorded);
    seen.watch_until(&mut ann, |s| s.told() == want).await;
    assert_eq!(seen.told(), want, "{}", case["name"]);
    instance.shutdown().await;
}
