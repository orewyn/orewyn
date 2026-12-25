//! The looks of new animals: a client sees the variant of the biome, vanilla's sheep colours,
//! babies among the mobs of a herd, and the same after a restart.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, PalettedContainer, Status, StatusPlan};

use crate::common;
use common::building::{joined, state, world};
use common::flat::Flat;
use common::vanilla::biomes;

use crate::mobs_hurt::spawned;

/// The indices of what tells looks apart.
const BABY: u8 = 16;
const SHEEP: u8 = 18;
const WOLF: u8 = 23;
/// The numbers of the dyes that sheep are born with.
const BROWN: i8 = 12;
const BLACK: i8 = 15;

/// [`Flat`] with every part of a chunk in one biome.
struct Land(Flat, u32);

impl WorldGenerator for Land {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.0.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.0.generate(ctx, chunk, status, near)?;
        for section in &mut chunk.sections {
            section.biomes = PalettedContainer::filled(section.biomes.strategy(), self.1);
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

/// An instance whose flat world of `ground` is all one biome, with vanilla's physics.
async fn land(biome: &str, ground: &str, storage: Option<&Path>) -> Instance {
    common::logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let worlds = world("creative", 0.5, storage)
        .replace("view-distance = 2", "view-distance = 4")
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{worlds}"
    );
    let config = Config::from_toml(&text).expect("test config");
    let flat = Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state(ground).unwrap(),
        glowstone: 0,
    };
    let biome = biomes().id(&format!("minecraft:{biome}")).expect("a biome");
    let providers = WorldProviders::default().generator("test:flat", Arc::new(Land(flat, biome)));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

/// Reads until `done` holds for what the client was told.
async fn until(client: &mut TestClient, mut done: impl FnMut(&[Other]) -> bool) -> Vec<Other> {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(client.others_for(Duration::from_millis(200)).await.unwrap());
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
    let seen = until(client, |s| {
        spawned(s, "sheep").len() == count && values(s, SHEEP).len() == count
    })
    .await;
    values(&seen, SHEEP)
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
        instance.command(&format!("summon {kind} {}.5 63 2.5", i * 2));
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
        for _ in 0..SHEEP_COUNT {
            instance.command("summon sheep 2.5 63 2.5");
        }
        let before = colours(&mut ann, SHEEP_COUNT).await;
        let usual = before.values().filter(|&&c| c == common).count();
        assert!(usual > SHEEP_COUNT / 2, "{biome}: {before:?}");
        assert!(usual < SHEEP_COUNT, "{biome}: {before:?}");
        instance.shutdown().await;

        let instance = land(biome, "stone", Some(dir.path())).await;
        let mut ann = joined(&instance, "Ann").await;
        // What she was told while she joined is gone, so she comes back to them.
        instance.command("tp Ann 1000 63 0.5");
        ann.others_for(Duration::from_secs(2)).await.unwrap();
        instance.command("tp Ann 0.5 63 0.5");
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
    // Rabbits and polar bears after the first of their group are always young.
    let instance = land("snowy_plains", "grass_block", None).await;
    let mut ann = joined(&instance, "Ann").await;
    let young = |s: &[Other]| {
        let babies = values(s, BABY);
        spawned(s, "rabbit")
            .iter()
            .any(|id| babies.get(id) == Some(&EntityDataValue::Boolean { value: true }))
    };
    until(&mut ann, young).await;
    instance.shutdown().await;
}
