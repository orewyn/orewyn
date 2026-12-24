//! A mob of a plugin, run as the mob template writes it (`test:mobs` is built from its
//! source): a client sees it walk around a wall to a player, keep out of lava, and go when
//! no player is near.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Other, Seen, TestClient};
use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Status, StatusPlan};

use crate::common;
use common::flat::{Flat, flat, registry};
use common::plugins;
use common::worlds::join;

/// The flat world, with a wall east of the spawn point and a pool of lava in the floor
/// beside the south end of the wall.
struct Arena {
    flat: Arc<Flat>,
    lava: u32,
}

/// The columns of the lava, `x` then `z`.
const LAVA: ([i32; 2], [i32; 2]) = ([2, 6], [4, 6]);
/// The wall stands at this `x`, from `-3` to `3`.
const WALL: i32 = 4;

fn in_lava(x: f64, z: f64) -> bool {
    let ([x0, x1], [z0, z1]) = LAVA;
    x >= f64::from(x0) && x < f64::from(x1 + 1) && z >= f64::from(z0) && z < f64::from(z1 + 1)
}

impl WorldGenerator for Arena {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, near)?;
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let ([lx0, lx1], [lz0, lz1]) = LAVA;
        for (x, z) in (x0..x0 + 16).flat_map(|x| (z0..z0 + 16).map(move |z| (x, z))) {
            if (lx0..=lx1).contains(&x) && (lz0..=lz1).contains(&z) {
                chunk.set_block(x, 62, z, self.lava);
            }
            if x == WALL && (-3..=3).contains(&z) {
                chunk.set_block(x, 63, z, self.flat.stone);
                chunk.set_block(x, 64, z, self.flat.stone);
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.flat.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

async fn start() -> (Instance, plugins::Dir) {
    let dir = plugins::package_of("orewyn_test_mobs");
    let world = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
        [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
        generator = \"test:arena\"\nphysics = \"vanilla:physics\"\nspawn = [0.5, 63.0, 0.5]\n";
    let lava = registry().state_id("minecraft:lava", &[]).unwrap();
    let arena = Arc::new(Arena { flat: flat(), lava });
    let providers = WorldProviders::default().generator("test:arena", arena);
    let config = plugins::config(&dir, world);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    (instance, dir)
}

/// The messages until `last`.
async fn until(client: &mut TestClient, last: &str) -> Vec<String> {
    let mut said = Vec::new();
    while said.last().is_none_or(|m| m != last) {
        match client.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => break,
        }
    }
    said
}

#[tokio::test]
async fn a_plugin_mob_walks_around_a_wall_to_a_player_and_keeps_out_of_lava() {
    let (instance, _dir) = start().await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    bob.wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();

    ann.command("worm 8 63 0").await.unwrap();
    let (said, seen) = tokio::join!(
        until(&mut ann, "The worm smells a player."),
        bob.others_for(Duration::from_secs(12))
    );
    assert_eq!(
        said.last().map(String::as_str),
        Some("The worm smells a player.")
    );

    let way: Vec<(f64, f64, f64)> = seen
        .unwrap()
        .iter()
        .filter_map(|o| match o {
            Other::Moved { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    assert!(way.iter().all(|&(x, _, z)| !in_lava(x, z)), "{way:?}");
    // It crosses the line of the wall past one of its ends.
    let wall = f64::from(WALL)..f64::from(WALL + 1);
    let at_wall = way.iter().filter(|&&(x, ..)| wall.contains(&x));
    assert!(at_wall.clone().count() > 0, "{way:?}");
    assert!(
        at_wall.into_iter().all(|&(.., z)| z < -3.0 || z >= 4.0),
        "{way:?}"
    );
    let &(x, _, z) = way.last().expect("it moved");
    assert!((x - 0.5).hypot(z - 0.5) < 2.0, "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_mob_far_from_every_player_goes() {
    let (instance, _dir) = start().await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("worm 300 63 0").await.unwrap();
    let said = until(&mut ann, "The worm burrows away.").await;
    assert_eq!(said, ["The worm burrows away."]);
    instance.shutdown().await;
}
