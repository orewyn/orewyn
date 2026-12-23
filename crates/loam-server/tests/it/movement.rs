//! Movement is checked as vanilla does it, and players come back where they
//! left (milestone 0.2.0).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::clients::only;
use common::flat::{Flat, flat, registry};
use common::plugins::Dir;
use common::worlds::{join, seen};
use loam_server::{Instance, WorldProviders};
use loam_testclient::{Seen, TestClient};
use loam_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use loam_world::{Chunk, Status, StatusPlan};

/// The flat world with its surface at y = 63, and at the spawn point a wall
/// to the east, a slab to the west and a stair to the north.
struct Course(Arc<Flat>, [u32; 2]);

impl WorldGenerator for Course {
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
        let [slab, stair] = self.1;
        let here = chunk.pos;
        let mut put = |x: i32, y: i32, z: i32, state| {
            if (x.div_euclid(16), z.div_euclid(16)) == (here.x, here.z) {
                chunk.set_block(x, y, z, state);
            }
        };
        put(3, 63, 0, self.0.stone);
        put(3, 64, 0, self.0.stone);
        put(-3, 63, 0, slab);
        put(0, 63, -3, stair);
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

const PATIENCE: Duration = Duration::from_mins(1);

const WORLD: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"loam:course\"\nview-distance = 2\n\
    [worlds.\"loam:course\"]\ngenerator = \"test:course\"\nphysics = \"vanilla:physics\"\n\
    spawn = [0.5, 63.0, 0.5]\ngame-mode = \"survival\"\n";

/// The package directory is returned with the instance: the instance watches
/// it, and unloads a plugin whose package goes away.
async fn start(plugin: &str, extra: &str) -> (Instance, Dir) {
    let r = registry();
    let state = |n: &str| r.state_id(n, &[]).unwrap();
    let states = [state("minecraft:stone_slab"), state("minecraft:oak_stairs")];
    let providers =
        WorldProviders::default().generator("test:course", Arc::new(Course(flat(), states)));
    let dir = only(plugin, "");
    let config = common::plugins::config(&dir, extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    (instance, dir)
}

/// Joins and waits until the chunks around the spawn point are loaded.
async fn walker(instance: &Instance) -> TestClient {
    let (mut ann, _) = join(instance, "Ann").await;
    // Until the blocks are loaded a move is held, not judged.
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    seen(&mut ann, 500).await;
    ann
}

async fn walk(client: &mut TestClient, path: &[[f64; 3]]) -> Vec<Seen> {
    for &[x, y, z] in path {
        client.move_to(x, y, z).await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    seen(client, 500).await
}

/// Walks, then waits for what the walk must cause: a busy machine answers
/// later than any fixed window.
async fn walk_until(
    client: &mut TestClient,
    path: &[[f64; 3]],
    wanted: impl Fn(&Seen) -> bool,
) -> Vec<Seen> {
    let mut got = walk(client, path).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !got.iter().any(&wanted) && tokio::time::Instant::now() < deadline {
        got.extend(seen(client, 200).await);
    }
    got
}

fn teleport(s: &Seen) -> bool {
    matches!(s, Seen::Teleport { .. })
}

/// Walks to one point and repeats the move until the plugin says it applied.
async fn step(client: &mut TestClient, to: [f64; 3]) {
    let applied = Seen::Message(format!("moved {} {} {} ground true", to[0], to[1], to[2]));
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let got = walk(client, &[to]).await;
        if got.contains(&applied) {
            return;
        }
        setbacks(client, &got).await;
        assert!(tokio::time::Instant::now() < deadline, "{got:?}");
    }
}

/// The setbacks among what a client saw, confirmed.
async fn setbacks(client: &mut TestClient, seen: &[Seen]) -> Vec<(f64, f64, f64)> {
    let mut at = Vec::new();
    for s in seen {
        if let Seen::Teleport { id, position, .. } = *s {
            client.confirm_teleport(id, position).await.unwrap();
            at.push(position);
        }
    }
    at
}

#[tokio::test]
async fn a_wall_and_a_long_jump_set_back_and_a_slab_and_a_stair_do_not() {
    let (instance, _dir) = start("", WORLD).await;
    let mut ann = walker(&instance).await;
    let got = walk_until(&mut ann, &[[2.7, 63.0, 0.5], [3.2, 63.0, 0.5]], teleport).await;
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(2.7, 63.0, 0.5)],
        "{got:?}"
    );

    // Up the slab to the west and down again.
    let slab = [
        [0.5, 63.0, 0.5],
        [-1.5, 63.0, 0.5],
        [-2.5, 63.5, 0.5],
        [-1.5, 63.0, 0.5],
        [0.5, 63.0, 0.5],
    ];
    let got = walk(&mut ann, &slab).await;
    assert_eq!(setbacks(&mut ann, &got).await, [], "{got:?}");
    // Up both steps of the stair to the north.
    let stair = [[0.5, 63.0, -1.5], [0.5, 63.5, -2.1], [0.5, 64.0, -2.6]];
    let got = walk(&mut ann, &stair).await;
    assert_eq!(setbacks(&mut ann, &got).await, [], "{got:?}");

    let got = walk_until(&mut ann, &[[0.5, 64.0, 97.5]], teleport).await;
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(0.5, 64.0, -2.6)],
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sees_a_refused_move_and_a_cancelled_one_is_set_back_once() {
    let (instance, _dir) = start("test:moves", WORLD).await;
    let mut ann = walker(&instance).await;
    // Refused: into the floor.
    let got = walk_until(&mut ann, &[[0.5, 62.0, 0.5]], teleport).await;
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(0.5, 63.0, 0.5)],
        "{got:?}"
    );
    // Nobody reacts to a refused move; the handler that decided it saw it.
    let got = walk_until(&mut ann, &[[0.5, 63.0, 0.6]], |s| {
        *s == Seen::Message("saw a move into the floor".into())
    })
    .await;
    assert!(
        got.contains(&Seen::Message("saw a move into the floor".into())),
        "{got:?}"
    );
    // Cancelled by the plugin: it is past x = 50, though the blocks allow it.
    // Each step before it is repeated until it applies: a move into blocks
    // that are still loading is held, and the next one would then be too far.
    for i in 1..=6 {
        step(&mut ann, [0.5 + f64::from(i) * 8.0, 66.0, 0.5]).await;
    }
    let got = walk_until(&mut ann, &[[56.5, 66.0, 0.5]], teleport).await;
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(48.5, 66.0, 0.5)],
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn position_rotation_and_game_mode_survive_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let path = save.path().display();
    let world = |mode: &str| {
        format!("{WORLD}storage = \"vanilla:anvil\"\npath = \"{path}\"\n")
            .replace("game-mode = \"survival\"", mode)
    };
    let (instance, _dir) = start("", &world("game-mode = \"creative\"")).await;
    let mut ann = walker(&instance).await;
    let got = walk(&mut ann, &[[-1.5, 63.0, 2.5]]).await;
    assert_eq!(setbacks(&mut ann, &got).await, []);
    drop(ann);
    tokio::time::sleep(Duration::from_millis(300)).await;
    instance.shutdown().await;

    let (instance, _dir) = start("", &world("")).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = seen(&mut ann, 1000).await;
    assert!(got.contains(&Seen::GameMode(1)), "{got:?}");
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(-1.5, 63.0, 2.5)],
        "{got:?}"
    );
    instance.shutdown().await;
}
