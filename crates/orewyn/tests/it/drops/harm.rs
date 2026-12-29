//! What destroys a dropped item (issue #2863): fire, lava, cactus and explosions, unless the
//! item resists that one.

use std::time::{Duration, Instant};

use crate::common::building::{joined, start, world};
use crate::common::clock::InGame as _;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

const STAR: &str = r#"{id:"minecraft:nether_star",count:1}"#;
const INGOT: &str = r#"{id:"minecraft:netherite_ingot",count:1}"#;
const DIRT: &str = r#"{id:"minecraft:dirt",count:1}"#;
/// Dirt with its own component, as a data pack or a command makes it.
const FIREPROOF: &str = concat!(
    r##"{id:"minecraft:dirt",count:1,"##,
    r##"components:{"minecraft:damage_resistant":{types:"#minecraft:is_fire"}}}"##,
);

/// The walls of a well around `4 63 0`, so that what is dropped into it stays in that cell.
const WALLS: [&str; 8] = [
    "3 63 0", "5 63 0", "4 63 -1", "4 63 1", "3 64 0", "5 64 0", "4 64 -1", "4 64 1",
];

/// A player near a well of items, and what it was told is gone.
struct Well {
    instance: Instance,
    ann: TestClient,
    gone: Vec<i32>,
}

impl Well {
    /// A well on `floor`.
    async fn new(floor: &str) -> Self {
        let instance = start(&world("survival", 0.5, None), "stone").await;
        let ann = joined(&instance, "Ann").await;
        let mut well = Self {
            instance,
            ann,
            gone: Vec::new(),
        };
        // Out of the way, so that nothing that an explosion throws is picked up.
        well.instance.command("tp Ann 0.5 63 12.5");
        well.set("4 62 0", floor).await;
        for wall in WALLS {
            well.set(wall, "stone").await;
        }
        well
    }

    async fn wait(&mut self, ms: u64) -> Vec<Other> {
        let time = Duration::from_millis(ms);
        let got = self.ann.others_in(time).await.unwrap();
        for event in &got {
            if let Other::Removed(ids) = event {
                self.gone.extend(ids);
            }
        }
        got
    }

    async fn set(&mut self, at: &str, block: &str) {
        self.instance.command(&format!("setblock {at} {block}"));
        self.wait(100).await;
    }

    /// Lets a dropper over the well drop the item, and returns the ID of its entity.
    async fn drop_in(&mut self, item: &str) -> i32 {
        let slot = item.replacen('{', "{Slot:0b,", 1);
        self.set("4 65 0", "air").await;
        self.set("4 65 0", &format!("dropper[facing=down]{{Items:[{slot}]}}"))
            .await;
        self.instance.command("setblock 5 65 0 redstone_block");
        let got = self.wait(1000).await;
        self.set("5 65 0", "air").await;
        let spawned = got.iter().find_map(|o| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        });
        spawned.unwrap_or_else(|| panic!("{got:?}"))
    }

    async fn open(&mut self) {
        for wall in WALLS {
            self.set(wall, "air").await;
        }
    }

    /// Which of `ids` are gone, once at least `count` of them are and a second more has
    /// passed.
    async fn destroyed(mut self, ids: &[i32], count: usize) -> Vec<bool> {
        let deadline = Instant::now() + Duration::from_secs(30);
        while ids.iter().filter(|id| self.gone.contains(id)).count() < count {
            assert!(Instant::now() < deadline, "{ids:?} {:?}", self.gone);
            self.wait(100).await;
        }
        self.wait(1000).await;
        self.instance.shutdown().await;
        ids.iter().map(|id| self.gone.contains(id)).collect()
    }
}

#[tokio::test]
async fn fire_destroys_dropped_items_that_do_not_resist_it() {
    let mut well = Well::new("netherrack").await;
    let ids = [
        well.drop_in(DIRT).await,
        well.drop_in(INGOT).await,
        well.drop_in(FIREPROOF).await,
    ];
    well.set("4 63 0", "fire").await;
    assert_eq!(well.destroyed(&ids, 1).await, [true, false, false]);
}

#[tokio::test]
async fn lava_destroys_dirt_but_not_netherite() {
    let mut well = Well::new("stone").await;
    let ids = [well.drop_in(INGOT).await, well.drop_in(DIRT).await];
    well.set("4 63 0", "lava").await;
    assert_eq!(well.destroyed(&ids, 1).await, [false, true]);
}

#[tokio::test]
async fn a_cactus_destroys_dirt_and_netherite() {
    let mut well = Well::new("sand").await;
    let ids = [well.drop_in(INGOT).await, well.drop_in(DIRT).await];
    well.open().await;
    well.set("4 63 0", "cactus").await;
    assert_eq!(well.destroyed(&ids, 2).await, [true, true]);
}

#[tokio::test]
async fn tnt_spares_a_nether_star_and_takes_netherite_and_dirt() {
    let mut well = Well::new("stone").await;
    let ids = [
        well.drop_in(STAR).await,
        well.drop_in(INGOT).await,
        well.drop_in(DIRT).await,
    ];
    well.open().await;
    well.set("5 63 0", "tnt").await;
    well.set("6 63 0", "redstone_block").await;
    assert_eq!(well.destroyed(&ids, 2).await, [false, true, true]);
}
