//! The setup of the portal tests: a save with all three dimensions, the items that stand in
//! for flint and steel, and a client that waits for blocks and arrivals.

use crate::common::clock::count_ticks;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockView, END_PORTAL, Effect, Held, ItemUse, Placed, Placement, Pos, Side,
    Stamps, Traits, Used,
};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::building::{HOTBAR, assert_blocks, item, providers, state, state_of};
use super::logs;
use super::worlds::seen;

/// The core lights no portal: a stick used on a block puts the portal of the tests into its
/// frame, and a blaze rod an end portal, which is heard as one that opens, on the
/// clicked side.
struct Sticks {
    nether_portal: u32,
    end_portal: u32,
}

impl orewyn_shared::world::behaviour::Builds for Sticks {}

impl orewyn_shared::world::behaviour::TakesHits for Sticks {}
impl orewyn_shared::world::behaviour::Weathers for Sticks {}

impl Stamps for Sticks {}

impl BlockBehaviour for Sticks {
    fn claims(&self, _: &str) -> bool {
        false
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn use_item(&self, _: &dyn BlockView, used: &ItemUse<'_>, _: &mut TickRandom) -> Used {
        let Some((block, side, _)) = used.clicked else {
            return Used::NotMine;
        };
        let (blocks, effects) = match used.item {
            "minecraft:stick" => (
                INSIDE.map(|at| (at, self.nether_portal)).to_vec(),
                Vec::new(),
            ),
            "minecraft:blaze_rod" => {
                let at = side.from(block);
                let heard = Effect::Level {
                    event: END_PORTAL,
                    data: 0,
                };
                (vec![(at, self.end_portal)], vec![(at, heard)])
            }
            _ => return Used::NotMine,
        };
        Used::Done {
            reaction: Reaction {
                blocks,
                effects,
                ..Reaction::default()
            },
            held: Held::Keep,
        }
    }

    fn traits(&self, _: u32) -> Traits {
        Traits {
            hardness: 0.0,
            needs_tool: false,
            full_cube: false,
            blocks_motion: false,
            fluid: false,
            leaves: false,
            replaceable: false,
            conductor: false,
        }
    }
}

/// The Nether portal of the tests: a 2 by 3 inside at x 1 and 2, y 64 to 66, z 3.
pub const INSIDE: [Pos; 6] = [
    [1, 64, 3],
    [2, 64, 3],
    [1, 65, 3],
    [2, 65, 3],
    [1, 66, 3],
    [2, 66, 3],
];
/// An overworld, its Nether and its End in one save folder.
pub fn save(path: &Path, mode: &str) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}",
        worlds(path, mode)
    );
    super::clock::fast(Config::from_toml(&text).expect("test config"))
}

/// The `[worlds]` tables of [`save`].
pub fn worlds(path: &Path, mode: &str) -> String {
    logs::capture();
    let table = |id: &str, kind: &str, spawn: &str| {
        format!(
            "[worlds.\"{id}\"]\ntype = \"minecraft:{kind}\"\ngame-mode = \"{mode}\"\n\
             generator = \"test:flat\"\nspawn = [{spawn}]\nstorage = \"vanilla:anvil\"\n\
             path = {:?}\n",
            path.display()
        )
    };
    format!(
        "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n{}{}{}",
        table("orewyn:world", "overworld", "0.5, 63.0, 0.5"),
        table("orewyn:nether", "the_nether", "0.5, 127.0, 0.5"),
        table("orewyn:end", "the_end", "0.5, 127.0, 0.5"),
    )
}

pub async fn start(config: &Config) -> Instance {
    let sticks = Sticks {
        nether_portal: state_of("nether_portal[axis=x]").unwrap(),
        end_portal: state("end_portal").unwrap(),
    };
    let providers = providers("stone").block_behaviour(Arc::new(sticks));
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

async fn hold(client: &mut TestClient, name: &str) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
}

pub async fn click(client: &mut TestClient, name: &str, at: Pos, face: BlockFace) {
    hold(client, name).await;
    client.use_item_on(at, face, 1).await.unwrap();
}

/// Waits until the client sees `want` at `at`.
pub async fn becomes(client: &mut TestClient, at: Pos, want: Option<u32>) {
    let [x, y, z] = at;
    for _ in 0..200 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}

/// Waits until a player that came through a portal can travel again. One that steps into a
/// portal sooner stays there until it leaves, as in vanilla.
pub async fn rested(instance: &Instance, client: &mut TestClient) {
    // Vanilla's cooldown of 10 ticks, and some for the move out of a portal to be read. In
    // ticks, because a busy machine runs fewer of them in a given time.
    let until = instance.kernel_stats().ticks() + 15;
    while instance.kernel_stats().ticks() < until {
        seen(client, 50).await;
    }
}

/// Where a travel put a client.
#[derive(Debug)]
pub struct Arrival {
    pub dimension: String,
    pub position: (f64, f64, f64),
}

/// Waits for the world change and the position that follows it, and confirms it.
pub async fn arrives(client: &mut TestClient) -> Arrival {
    let mut dimension = None;
    for _ in 0..600 {
        let next = client.next_seen(Duration::from_millis(100)).await.unwrap();
        match next {
            Some(Seen::Respawn { dimension: d, .. }) => dimension = Some(d),
            Some(Seen::Teleport { id, position, .. }) => {
                client.confirm_teleport(id, position).await.unwrap();
                if let Some(dimension) = dimension {
                    return Arrival {
                        dimension,
                        position,
                    };
                }
            }
            _ => {}
        }
    }
    panic!("no arrival: {:#?}", logs::lines());
}

pub async fn build_frame(client: &mut TestClient) {
    // The bottom row and the two columns on the floor, then the top between the columns.
    for x in 0..4 {
        click(client, "obsidian", [x, 62, 3], BlockFace::Up).await;
    }
    for x in [0, 3] {
        for y in 63..67 {
            click(client, "obsidian", [x, y, 3], BlockFace::Up).await;
        }
    }
    click(client, "obsidian", [0, 67, 3], BlockFace::East).await;
    click(client, "obsidian", [3, 67, 3], BlockFace::West).await;
    becomes(client, [2, 67, 3], state("obsidian")).await;
}

pub async fn light(client: &mut TestClient) {
    click(client, "stick", [1, 63, 3], BlockFace::Up).await;
    for at in INSIDE {
        becomes(client, at, state_of("nether_portal[axis=x]")).await;
    }
}
