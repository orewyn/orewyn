//! Block entities that a plugin claims: `test:movers` moves and crafts items from a hopper and
//! a crafter that the world had before the plugin started, between containers of the core, and
//! a comparator reads what it wrote
//! ([ADR-0820](../../../../../docs/adr/ADR-0820-plugins-run-block-entities.md)).

use crate::common::clock::hurry;
use crate::common::recipes;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::{Encode, Nbt, NbtCompound, NbtList};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, Status, StatusPlan};

use crate::common;
use common::building::{item, joined, state, state_of, world};
use common::flat::{Flat, flat};
use common::inventory::Player;
use common::plugins::{Dir, config, stage};
use common::scene;
use common::worlds::seen;

/// The chest above the claimed hopper, which stands on a furnace of the core.
const SOURCE: [i32; 3] = [2, 65, 0];
const FURNACE: [i32; 3] = [2, 63, 0];
/// The claimed crafter stands on a barrel, which opens under it as a chest would not; a
/// comparator reads that barrel.
const CRAFTER: [i32; 3] = [2, 64, 3];
const OUTPUT: [i32; 3] = [2, 63, 3];
const COMPARATOR: [i32; 3] = [3, 63, 3];

const MOVERS: &str = "id = \"test:movers\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:inventory/read\",\n\
     \"host:inventory/write\", \"host:recipes/read\", \"host:log/write\", \"host:entities/write\",\n\
     \"host:players/read\", \"host:progress/write\"]\n\
     [blocks]\n\"minecraft:hopper\" = [\"block-entity-tick\"]\n\
     \"minecraft:crafter\" = [\"block-entity-tick\"]\n";

/// A block entity with a `type` ID and the items `(slot, id, count)`.
fn entity(id: &str, items: &[(i8, &str, i32)]) -> Vec<u8> {
    let items = items.iter().map(|&(slot, id, count)| {
        Nbt::Compound(
            NbtCompound::new()
                .with("Slot", Nbt::Byte(slot))
                .with("id", Nbt::String(format!("minecraft:{id}")))
                .with("count", Nbt::Int(count)),
        )
    });
    let mut nbt = Vec::new();
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{id}")))
        .with("Items", Nbt::List(NbtList::new(items.collect()).unwrap()))
        .encode(&mut nbt);
    nbt
}

/// A position, a state and the block entity that it has.
type Placed = ([i32; 3], &'static str, Option<Vec<u8>>);

/// Flat stone with the two columns of containers.
struct Machines(Arc<Flat>, &'static [(i8, &'static str, i32)]);

impl WorldGenerator for Machines {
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
        let blocks: [Placed; 6] = [
            (SOURCE, "chest", Some(entity("chest", self.1))),
            ([2, 64, 0], "hopper", Some(entity("hopper", &[]))),
            (FURNACE, "furnace", Some(entity("furnace", &[]))),
            (
                CRAFTER,
                "crafter",
                Some(entity("crafter", &[(4, "oak_log", 1)])),
            ),
            (OUTPUT, "barrel", Some(entity("barrel", &[]))),
            (COMPARATOR, "comparator[facing=west]", None),
        ];
        for ([x, y, z], name, nbt) in blocks {
            if (x >> 4, z >> 4) != (chunk.pos.x, chunk.pos.z) {
                continue;
            }
            chunk.set_block(x, y, z, state_of(name).unwrap());
            if let Some(nbt) = nbt {
                let pos = BlockPos { x, y, z };
                chunk
                    .block_entities
                    .make_mut()
                    .insert(pos, BlockEntity { pos, nbt });
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

async fn start(dir: &Dir, source: &'static [(i8, &'static str, i32)]) -> Instance {
    common::logs::capture();
    let providers =
        WorldProviders::default().generator("test:flat", Arc::new(Machines(flat(), source)));
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let config = config(dir, &world("creative", 0.5, Some(&folder)));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

/// The item and count of a slot of the screen.
fn slot(ann: &Player, slot: usize) -> Option<(i32, i32)> {
    ann.screen().at(slot).map(|s| (s.item, s.count))
}

#[tokio::test]
async fn a_plugin_moves_and_crafts_items_from_the_block_entities_it_claims() {
    assert!(state("crafter").is_some());
    let movers = MOVERS.to_owned();
    let dir = stage(&[("orewyn_test_movers", &[movers])]);
    let instance = start(&dir, &[(0, "dirt", 1), (1, "cobblestone", 3)]).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // The comparator hears of the planks that the crafter put into the chest.
    let lit = state_of("comparator[facing=west,powered=true]");
    let [x, y, z] = COMPARATOR;
    for _ in 0..100 {
        if ann.client.block_at(x, y, z) == lit {
            break;
        }
        seen(&mut ann.client, 100).await;
    }
    assert_eq!(ann.client.block_at(x, y, z), lit);

    ann.use_on(OUTPUT).await;
    assert_eq!(slot(&ann, 0), Some((item("oak_planks"), 4)));
    ann.close().await;
    // The dirt stays: only the plugin's rule runs for the hopper.
    ann.use_on(SOURCE).await;
    assert_eq!(slot(&ann, 0), Some((item("dirt"), 1)));
    assert_eq!(slot(&ann, 1), None);
    ann.close().await;
    ann.use_on(FURNACE).await;
    assert_eq!(slot(&ann, 0), Some((item("cobblestone"), 3)));
    instance.shutdown().await;
}

/// A plugin that traps is paused, and the world with its claimed blocks stays.
#[tokio::test]
async fn a_paused_plugin_leaves_the_world_of_its_blocks() {
    let dir = stage(&[("orewyn_test_movers", &[MOVERS.to_owned()])]);
    let instance = start(&dir, &[(0, "bedrock", 1)]).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // Long enough to trap until it is paused, and for ticks in the pause.
    seen(&mut ann.client, 2000).await;
    ann.use_on(SOURCE).await;
    assert_eq!(slot(&ann, 0), Some((item("bedrock"), 1)));
    instance.shutdown().await;
}

/// The same through the level of a block hook: a claimed hopper feeds a composter, a jukebox
/// and a campfire.
#[tokio::test]
async fn a_claimed_hopper_feeds_blocks_without_a_screen() {
    hurry();
    let dir = scene::add(stage(&[("orewyn_test_movers", &[MOVERS.to_owned()])]));
    let instance = start(&dir, &[]).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let columns = [
        (-2, "composter", "pumpkin_pie"),
        (-4, "jukebox", "music_disc_cat"),
        (-6, "campfire", "beef"),
        (-8, "jukebox", "music_disc_13"),
    ];
    for (x, holder, item) in columns {
        scene::block(&instance, [x, 63, 0], holder);
        scene::block(&instance, [x, 64, 0], "hopper{Items:[]}");
        let chest = format!("chest{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}");
        scene::block(&instance, [x, 65, 0], &chest);
    }
    let composted = state_of("composter[level=1]");
    let playing = state_of("jukebox[has_record=true]");
    ann.until(|ann| {
        ann.client.block_at(-2, 63, 0) == composted
            && ann.client.block_at(-4, 63, 0) == playing
            && ann.client.block_at(-8, 63, 0) == state("air")
    })
    .await;
    // The disc of a jukebox that the call broke brings no jukebox back.
    let gone = |p: &Player| p.client.block_at(-8, 63, 0) == state("air");
    ann.stays(500, gone).await;
    // The beef cooks and pops off the fire, to where Ann stands.
    scene::teleport(&instance, "Ann", [-5.5, 63.5, 0.5]);
    ann.until(|ann| {
        let cooked = item("cooked_beef");
        ann.own.slots.iter().any(|s| s.1.item == cooked)
    })
    .await;
    instance.shutdown().await;
}
