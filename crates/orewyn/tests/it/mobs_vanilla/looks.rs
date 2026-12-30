//! The looks of new animals: a client sees the variant of the biome, vanilla's sheep colours,
//! babies among the mobs of a herd, and the same after a restart.

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::{count_ticks, hurry};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockPos, Chunk, DimensionType, HeightmapKind, PalettedContainer, Status, StatusPlan,
};

use crate::common;
use common::building::{joined, plain, state, with_mobs, world};
use common::vanilla::biomes;
use common::worlds::join;

use crate::mobs_hurt::spawned;

/// The indices of what tells looks apart.
const BABY: u8 = 16;
const SHEEP: u8 = 18;
const WOLF: u8 = 23;
/// The numbers of the dyes that sheep are born with.
const BROWN: i8 = 12;
const BLACK: i8 = 15;

/// One layer of ground at the bottom of the world, all of one biome. The spawn cycle draws a
/// height between the bottom and the ground, so a thin world has a herd in its first cycle.
struct Land {
    ground: u32,
    stone: u32,
    biome: u32,
}

/// The height that mobs and players stand at.
const FEET: i32 = -63;

/// The ground reaches this far from the spawn point, and stone lies beyond. A client with a
/// view distance of 4 is told of entities up to 64 blocks away, so no animal can spawn out of
/// its sight and fill the cap.
const MEADOW: i32 = 60;

impl WorldGenerator for Land {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for z in z0..z0 + 16 {
            for x in x0..x0 + 16 {
                let near = x * x + z * z <= MEADOW * MEADOW;
                let block = if near { self.ground } else { self.stone };
                chunk.set_block(x, FEET - 1, z, block);
            }
        }
        for section in &mut chunk.sections {
            section.biomes = PalettedContainer::filled(section.biomes.strategy(), self.biome);
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, [1; 256]);
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        Some([0, FEET, 0].into())
    }

    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![DimensionType::OVERWORLD.to_owned()])
    }
}

/// An instance whose world of `ground` is all one biome, with vanilla's physics.
async fn land(biome: &str, ground: &str, storage: Option<&Path>) -> Instance {
    let worlds = world("creative", 0.5, storage)
        .replace("view-distance = 2", "view-distance = 4")
        .replace("63.0", "-63.0");
    let config = plain(&with_mobs(&worlds));
    let generator = Land {
        ground: state(ground).unwrap(),
        stone: state("stone").unwrap(),
        biome: biomes().id(&format!("minecraft:{biome}")).expect("a biome"),
    };
    let providers = WorldProviders::default().generator("test:flat", Arc::new(generator));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Reads until `done` holds for what the client was told.
async fn until(client: &mut TestClient, mut done: impl FnMut(&[Other]) -> bool) -> Vec<Other> {
    let deadline = clock::now() + Duration::from_secs(90);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(client.others_in(Duration::from_millis(200)).await.unwrap());
    }
    seen
}

/// The last value at `index` that the client was told for each entity.
fn values(seen: &[Other], index: u8) -> BTreeMap<i32, EntityDataValue> {
    seen.iter()
        .filter_map(|o| match o {
            Other::Described { id, values } => {
                let value = values.iter().find(|v| v.0 == index)?;
                Some((*id, value.1.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The colour of each of the `count` sheep, once the client knows them all.
async fn colours(client: &mut TestClient, count: usize) -> BTreeMap<i32, i8> {
    // Slimes spawn here by themselves and send their size at the same index.
    let of_sheep = |s: &[Other]| {
        let sheep = spawned(s, "sheep");
        let mut told = values(s, SHEEP);
        told.retain(|id, _| sheep.contains(id));
        told
    };
    let seen = until(client, |s| {
        spawned(s, "sheep").len() == count && of_sheep(s).len() == count
    })
    .await;
    of_sheep(&seen)
        .into_iter()
        .filter_map(|(id, value)| match value {
            EntityDataValue::Byte { value } => Some((id, value & 0x0f)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn animals_of_a_cold_biome_are_of_its_kind() {
    let instance = land("snowy_taiga", "stone", None).await;
    let mut ann = joined(&instance, "Ann").await;
    let kinds = ["cow", "pig", "chicken", "wolf"];
    for (i, kind) in kinds.iter().enumerate() {
        instance.command(&format!("summon {kind} {}.5 {FEET} 2.5", i * 2));
    }
    // Cold is the first of each climate, ashen the first of the wolves.
    let cold = |seen: &[Other], kind: &str, index: u8| {
        let id = spawned(seen, kind).first().copied()?;
        values(seen, index).remove(&id)
    };
    let told = [("cow", 18), ("pig", 19), ("chicken", 18), ("wolf", WOLF)];
    let seen = until(&mut ann, |s| {
        told.iter().all(|&(kind, i)| cold(s, kind, i).is_some())
    })
    .await;
    let first = VarInt(0);
    assert_eq!(
        told.map(|(kind, i)| cold(&seen, kind, i).unwrap()),
        [
            EntityDataValue::CowVariant { value: first },
            EntityDataValue::PigVariant { value: first },
            EntityDataValue::ChickenVariant { value: first },
            EntityDataValue::WolfVariant { value: first },
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn sheep_have_the_colours_of_their_biome_and_keep_them_over_a_restart() {
    const SHEEP_COUNT: usize = 60;
    // Brown is the common colour of warm biomes, black that of cold ones.
    for (biome, common) in [("savanna", BROWN), ("snowy_plains", BLACK)] {
        let dir = tempfile::tempdir().unwrap();
        let instance = land(biome, "stone", Some(dir.path())).await;
        let mut ann = joined(&instance, "Ann").await;
        // Apart from each other: many on one spot cram each other to death.
        for i in 0..SHEEP_COUNT {
            let (x, z) = (2 * (i % 10), 2 * (i / 10));
            instance.command(&format!("summon sheep {x}.5 {FEET} {z}.5"));
        }
        let before = colours(&mut ann, SHEEP_COUNT).await;
        let usual = before.values().filter(|&&c| c == common).count();
        assert!(usual > SHEEP_COUNT / 2, "{biome}: {before:?}");
        assert!(usual < SHEEP_COUNT, "{biome}: {before:?}");
        instance.shutdown().await;

        let instance = land(biome, "stone", Some(dir.path())).await;
        let mut ann = joined(&instance, "Ann").await;
        // What she was told while she joined is gone, so she comes back to them.
        instance.command("tp Ann 1000 -63 0.5");
        ann.others_in(Duration::from_secs(2)).await.unwrap();
        instance.command("tp Ann 0.5 -63 0.5");
        let after = colours(&mut ann, SHEEP_COUNT).await;
        let sorted = |of: &BTreeMap<i32, i8>| {
            let mut all: Vec<i8> = of.values().copied().collect();
            all.sort_unstable();
            all
        };
        assert_eq!(sorted(&after), sorted(&before), "{biome}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_herd_that_spawns_has_babies_among_it() {
    // Rabbits and polar bears after the first of their group are always young. The wait for
    // a herd is long and random.
    hurry();
    let instance = land("snowy_plains", "grass_block", None).await;
    // Not `joined`: its wait for chunks reads and drops what arrives meanwhile. The first
    // herd may be among that, and it fills the cap, so no other one ever spawns.
    let (mut ann, _) = join(&instance, "Ann").await;
    clock::sleep(Duration::from_secs(5)).await;
    let young = |s: &[Other]| {
        let babies = values(s, BABY);
        spawned(s, "rabbit")
            .iter()
            .any(|id| babies.get(id) == Some(&EntityDataValue::Boolean { value: true }))
    };
    until(&mut ann, young).await;
    instance.shutdown().await;
}
