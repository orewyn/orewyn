//! What destroys a dropped item (issue #2863): fire, lava, cactus and explosions, unless the
//! item resists that one.

use crate::common::building::{joined, world};
use crate::common::lists::Lists;
use crate::common::scene;
use crate::common::scene::start;
use crate::common::worlds::{others_until, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

const STAR: &str = r#"{id:"minecraft:nether_star",count:1}"#;
const INGOT: &str = r#"{id:"minecraft:netherite_ingot",count:1}"#;
const DIRT: &str = r#"{id:"minecraft:dirt",count:1}"#;
/// Dirt with its own component, as a data pack or a command makes it.
const FIREPROOF: &str = concat!(
    r##"{id:"minecraft:dirt",count:1,"##,
    r##"components:{"minecraft:damage_resistant":{types:"#minecraft:is_fire"}}}"##,
);

/// A shulker box that holds a netherite ingot and dirt.
const SHULKER: &str = concat!(
    r#"{id:"minecraft:shulker_box",count:1,components:{"minecraft:container":["#,
    r#"{slot:0,item:{id:"minecraft:netherite_ingot",count:1}},"#,
    r#"{slot:1,item:{id:"minecraft:dirt",count:1}}]}}"#,
);

/// The walls of a well around `4 63 0`, so that what is dropped into it stays in that cell.
const WALLS: [[i32; 3]; 8] = [
    [3, 63, 0],
    [5, 63, 0],
    [4, 63, -1],
    [4, 63, 1],
    [3, 64, 0],
    [5, 64, 0],
    [4, 64, -1],
    [4, 64, 1],
];

/// Whether the entity was last shown on the floor of the well with no velocity.
fn rests(got: &[Other], entity: i32) -> bool {
    let height = got.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == entity => Some(position.1),
        _ => None,
    });
    let velocity = got.iter().rev().find_map(|o| match o {
        Other::Velocity { id, velocity } if *id == entity => Some(*velocity),
        _ => None,
    });
    height.is_some_and(|y| (y - 63.0).abs() < 1.0e-3)
        && velocity.is_some_and(|(x, y, z)| x.abs() + y.abs() + z.abs() < 1.0e-3)
}

/// A player near a well of items.
struct Well {
    instance: Instance,
    ann: TestClient,
    /// Holds the operators file, which would land in the checkout.
    _lists: Lists,
}

impl Well {
    /// A well on `floor`.
    async fn new(floor: &str) -> Self {
        // Ann is an operator there, and counts the items by command.
        let lists = Lists::new("drops-harm");
        let config = lists.toml() + &world("survival", 0.5, None);
        let instance = start(&config, "stone").await;
        let ann = joined(&instance, "Ann").await;
        // Only the dropped items are counted, not what an explosion takes.
        scene::gamerule(&instance, "block_drops", false);
        // Out of the way, so that nothing that an explosion throws is picked up.
        scene::teleport(&instance, "Ann", [0.5, 63.0, 12.5]);
        let well = Self {
            instance,
            ann,
            _lists: lists,
        };
        well.set([4, 62, 0], floor);
        for wall in WALLS {
            well.set(wall, "stone");
        }
        well
    }

    fn set(&self, at: [i32; 3], block: &str) {
        scene::block(&self.instance, at, block);
    }

    /// Lets a dropper over the well drop the item, and returns the ID of its entity.
    async fn drop_in(&mut self, item: &str) -> i32 {
        let slot = item.replacen('{', "{Slot:0b,", 1);
        self.set([4, 65, 0], "air");
        self.set(
            [4, 65, 0],
            &format!("dropper[facing=down]{{Items:[{slot}]}}"),
        );
        self.set([5, 65, 0], "redstone_block");
        let spawned = |o: &Other| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        };
        // Until it lies still on the floor, so that opening the well does not let it slide.
        let landed = |got: &[Other]| got.iter().find_map(spawned).filter(|&id| rests(got, id));
        let got = others_until(&mut self.ann, |got| landed(got).is_some()).await;
        self.set([5, 65, 0], "air");
        let id = landed(&got);
        id.unwrap_or_else(|| panic!("{got:?}"))
    }

    fn open(&self) {
        for wall in WALLS {
            self.set(wall, "air");
        }
    }

    /// Waits until the `destroyed` items are gone, then checks that `left` items are there.
    /// One hazard reaches them all in the same tick, so what it takes is gone by then.
    async fn check(mut self, destroyed: &[i32], left: usize) {
        let gone = |got: &[Other], id: &i32| {
            got.iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(id)))
        };
        let got = others_until(&mut self.ann, |got| {
            destroyed.iter().all(|id| gone(got, id))
        })
        .await;
        assert!(destroyed.iter().all(|id| gone(&got, id)), "{got:?}");
        let counted = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with("Test "));
        self.ann
            .command("execute if entity @e[type=item]")
            .await
            .unwrap();
        let read = async |c: &mut TestClient, time| c.seen_for(time).await;
        let said = until(&mut self.ann, read, |got| got.iter().any(counted)).await;
        let expected = match left {
            0 => "Test failed".to_owned(),
            n => format!("Test passed. Count: {n}"),
        };
        let expected = Seen::Message(expected);
        assert!(said.contains(&expected), "{said:?}");
        self.instance.shutdown().await;
    }
}

#[tokio::test]
async fn fire_destroys_dropped_items_that_do_not_resist_it() {
    let mut well = Well::new("netherrack").await;
    let dirt = well.drop_in(DIRT).await;
    well.drop_in(INGOT).await;
    well.drop_in(FIREPROOF).await;
    well.set([4, 63, 0], "fire");
    well.check(&[dirt], 2).await;
}

#[tokio::test]
async fn lava_destroys_dirt_but_not_netherite() {
    let mut well = Well::new("stone").await;
    well.drop_in(INGOT).await;
    let dirt = well.drop_in(DIRT).await;
    well.set([4, 63, 0], "lava");
    well.check(&[dirt], 1).await;
}

#[tokio::test]
async fn a_cactus_destroys_dirt_and_netherite() {
    let mut well = Well::new("sand").await;
    let ids = [well.drop_in(INGOT).await, well.drop_in(DIRT).await];
    well.open();
    well.set([4, 63, 0], "cactus");
    well.check(&ids, 0).await;
}

#[tokio::test]
async fn tnt_spares_a_nether_star_and_takes_netherite_and_dirt() {
    let mut well = Well::new("stone").await;
    well.drop_in(STAR).await;
    let ids = [well.drop_in(INGOT).await, well.drop_in(DIRT).await];
    well.open();
    well.set([5, 63, 0], "tnt");
    well.set([6, 63, 0], "redstone_block");
    well.check(&ids, 1).await;
}

#[tokio::test]
async fn a_destroyed_shulker_box_drops_what_it_held() {
    let mut well = Well::new("stone").await;
    let shulker = well.drop_in(SHULKER).await;
    well.open();
    well.set([5, 63, 0], "tnt");
    well.set([6, 63, 0], "redstone_block");
    well.check(&[shulker], 2).await;
}
