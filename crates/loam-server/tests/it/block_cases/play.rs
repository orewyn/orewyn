//! Plays one case: the setup is generated with the world, a creative client does the steps,
//! and the area that the client sees is compared with vanilla's after each.
//!
//! Scheduled ticks are frozen, as in the recorder. Every step ends with a barrier that the
//! instance acknowledges after what it changed, so nothing depends on timing.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use loam_config::Config;
use loam_server::{Instance, WorldProviders};
use loam_testclient::protocol::generated::play::serverbound::UseItemOn;
use loam_testclient::protocol::generated::types::{
    BlockFace, BlockHit, InteractionHand, PlayerActionKind,
};
use loam_testclient::protocol::{Position, VarInt};
use loam_testclient::{Seen as Heard, TestClient};
use loam_vanilla::worldgen::features::StateRegistry;
use loam_world::behaviour::{BlockBehaviour, BlockView};
use loam_world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use loam_world::ticks::TickRandom;
use loam_world::{Chunk, Status, StatusPlan};

use super::case::{Blocks, Case, Pos, STAND, Seen, Step, Use};
use crate::common::building::{HOTBAR, dig, item, joined, state};
use crate::common::flat::Flat;
use crate::common::logs;

/// Where the origin of a case is in the world: on the stone of the flat world.
const ORIGIN: Pos = [0, 63, 0];
/// The hotbar slot that stays empty.
const EMPTY_HAND: i16 = 8;
/// Far longer than any answer takes.
const PATIENCE: Duration = Duration::from_secs(60);

fn world_pos([x, y, z]: Pos) -> Pos {
    [x + ORIGIN[0], y + ORIGIN[1], z + ORIGIN[2]]
}

/// The flat world with the blocks of a case.
struct Setup {
    flat: Arc<Flat>,
    blocks: Blocks,
}

impl WorldGenerator for Setup {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.flat.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, near)?;
        for &(at, state) in &self.blocks {
            let [x, y, z] = world_pos(at);
            if (x.div_euclid(16), z.div_euclid(16)) == (chunk.pos.x, chunk.pos.z) {
                chunk.set_block(x, y, z, state);
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

async fn start(case: &Case) -> Instance {
    logs::capture();
    let flat = Arc::new(Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state("stone").unwrap(),
        glowstone: 0,
    });
    let setup = Setup {
        flat,
        blocks: case.setup.clone(),
    };
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let spawn = [0, 1, 2].map(|i| STAND[i] + f64::from(ORIGIN[i]));
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [tick]\nrandom-tick-speed = 0\n[worlds]\nview-distance = 2\n\
         [worlds.\"loam:world\"]\ngame-mode = \"creative\"\ngenerator = \"test:case\"\n\
         spawn = [{:?}, {:?}, {:?}]\n",
        spawn[0], spawn[1], spawn[2]
    );
    let config = Config::from_toml(&text).unwrap();
    let providers = WorldProviders::default().generator("test:case", Arc::new(setup));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap()
}

struct Player {
    client: TestClient,
    sequence: i32,
}

impl Player {
    /// Returns once the instance has done everything sent before, and its changes are here.
    async fn barrier(&mut self) {
        self.sequence += 1;
        let abort = PlayerActionKind::AbortDestroyBlock;
        dig(&mut self.client, abort, ORIGIN, self.sequence).await;
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.client.next_seen(left).await.unwrap() {
                Some(Heard::BlockAck(n)) if n >= self.sequence => return,
                Some(_) => {}
                None => panic!("no acknowledgement of {}", self.sequence),
            }
        }
    }

    async fn use_on(&mut self, u: &Use) {
        let slot = match &u.item {
            Some(name) => {
                let name = name.trim_start_matches("minecraft:");
                self.client
                    .set_creative_slot(HOTBAR, item(name))
                    .await
                    .unwrap();
                0
            }
            None => EMPTY_HAND,
        };
        self.client.select_slot(slot).await.unwrap();
        self.client.sneak(u.sneak).await.unwrap();
        self.client.look(u.yaw, u.pitch).await.unwrap();
        // The look and the stance apply in a tick before the click.
        self.barrier().await;
        let face = match u.face.as_str() {
            "down" => BlockFace::Down,
            "up" => BlockFace::Up,
            "north" => BlockFace::North,
            "south" => BlockFace::South,
            "west" => BlockFace::West,
            "east" => BlockFace::East,
            other => panic!("no face {other}"),
        };
        let [x, y, z] = world_pos(u.against);
        let [cursor_x, cursor_y, cursor_z] = u.cursor;
        let hit = BlockHit {
            pos: Position::new(x, y, z).unwrap(),
            face,
            cursor_x,
            cursor_y,
            cursor_z,
            inside: false,
            world_border: false,
        };
        self.sequence += 1;
        self.client
            .send_packet(&UseItemOn {
                hand: InteractionHand::MainHand,
                hit,
                sequence: VarInt(self.sequence),
            })
            .await
            .unwrap();
    }

    fn sees(&self, at: Pos) -> Option<u32> {
        let [x, y, z] = world_pos(at);
        self.client.block_at(x, y, z)
    }
}

/// The client's blocks, at the positions of the case.
struct Seeing<'a>(&'a Player);

impl BlockView for Seeing<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.0.sees(pos)
    }
}

/// How the client's area differs from `want`.
fn differences(
    player: &Player,
    want: &BTreeMap<Pos, u32>,
    ignore: &[String],
    states: &StateRegistry,
) -> Vec<String> {
    let show = |s: Option<u32>| s.map_or("nothing".to_owned(), |s| states.text(s));
    let kept = |s: u32| {
        ignore.iter().fold(s, |s, property| {
            let block = states.default_state(states.name(s));
            let value = block.and_then(|b| states.get(b, property));
            value.map_or(s, |v| states.with(s, property, v))
        })
    };
    want.iter()
        .filter(|(at, state)| player.sees(**at).map(kept) != Some(kept(**state)))
        .map(|(at, state)| {
            format!(
                "{at:?} is {}, vanilla {}",
                show(player.sees(*at)),
                show(Some(*state))
            )
        })
        .collect()
}

/// The outcomes of our random tick that vanilla never had.
fn strange(
    player: &Player,
    at: Pos,
    times: u64,
    allowed: &[Blocks],
    behaviour: &dyn BlockBehaviour,
) -> Vec<String> {
    let view = Seeing(player);
    let Some(state) = view.state(at) else {
        return vec![format!("{at:?} is not loaded")];
    };
    let mut found = BTreeMap::new();
    for seed in 0..times {
        let mut source = TickRandom::new(&[seed]);
        let mut got = behaviour.random_tick(&view, at, state, &mut source).blocks;
        got.retain(|(p, s)| view.state(*p) != Some(*s));
        got.sort_by_key(|([x, y, z], _)| [*y, *z, *x]);
        if !allowed.contains(&got) {
            found.insert(got, seed);
        }
    }
    found
        .iter()
        .map(|(got, seed)| format!("random tick {seed} at {at:?} gives {got:?}, vanilla never"))
        .collect()
}

/// What differs from vanilla, at the first step where something does.
pub async fn play(case: &Case, states: &StateRegistry) -> Vec<String> {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let behaviour = loam_vanilla::blocks::VanillaBlocks::load(&data).unwrap();
    let instance = start(case).await;
    let stats = instance.kernel_stats();
    let pace = stats.pace();
    pace.freeze_block_ticks();
    let mut player = Player {
        client: joined(&instance, "Ann").await,
        sequence: 0,
    };
    player.barrier().await;

    // What the recorder saw, starting from the setup.
    // Looked up once: each lookup by name reads the registry again, which takes long enough
    // over an area to time the client out.
    let [stone, air] = ["stone", "air"].map(|n| states.parse(&format!("minecraft:{n}")).unwrap());
    let ground = |at: &Pos| if at[1] < 0 { stone } else { air };
    let mut want: BTreeMap<Pos, u32> = case.area().iter().map(|p| (*p, ground(p))).collect();
    want.extend(case.setup.iter().copied());

    let mut wrong = differences(&player, &want, &case.ignore, states);
    for (number, (step, seen)) in case.steps.iter().enumerate() {
        if !wrong.is_empty() {
            break;
        }
        match step {
            Step::Use(u) => player.use_on(u).await,
            Step::Break(at) => {
                player.sequence += 1;
                let start = PlayerActionKind::StartDestroyBlock;
                dig(&mut player.client, start, world_pos(*at), player.sequence).await;
            }
            Step::Ticks(n) => {
                for _ in 0..*n {
                    pace.step_block_ticks();
                    while pace.has_block_steps() {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
            }
            Step::Random { .. } => {}
        }
        player.barrier().await;
        match (step, seen) {
            (Step::Random { at, times }, Seen::Outcomes(allowed)) => {
                wrong = strange(&player, *at, *times, allowed, &behaviour);
            }
            (_, Seen::Changes(changes)) => {
                want.extend(changes.iter().copied());
                wrong = differences(&player, &want, &case.ignore, states);
            }
            _ => wrong.push("the recording does not fit; record it again".to_owned()),
        }
        wrong = wrong
            .iter()
            .map(|w| format!("step {}: {w}", number + 1))
            .collect();
    }
    drop(player);
    instance.shutdown().await;
    wrong
}
