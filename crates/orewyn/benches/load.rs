//! Benchmark: the tick under load. Players who each move once a tick, with
//! nobody watching, with a query plugin, and with a WebAssembly plugin that
//! reacts to or decides every move. The number is the median time of one
//! tick, and that time for each move. Run with
//! `cargo bench -p orewyn-host --bench load` after `cargo xtask plugins`
//! ([ADR 0216](../../../docs/adr/0216-events-under-load.md)).

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::default_trait_access,
    reason = "a benchmark prints"
)]

mod common;

use std::path::Path;
use std::time::Duration;

use common::{headless, step, temp, wasm};
use orewyn::model::{Acted, ClientAction, ConnectionInfo, Fed, Input, Movement, PlayerProfile};
use orewyn::plugin::host::Headless;
use uuid::Uuid;

const TICKS: usize = 2_000;
const WARM_UP: usize = 100;

/// The permissions that the component of the client test plugins imports.
const CLIENT_PERMS: &str = "[permissions]\nrequest = [\"host:clients/read\", \
    \"host:clients/manage\", \"host:players/message\", \"host:settings/read\", \
    \"host:display/write\", \"host:menus/write\", \"host:blocks/read\", \"host:worlds/read\", \
    \"host:players/read\"]\n";

/// One row of the report: the package, the plugin and what it subscribes to.
struct Load {
    label: &'static str,
    plugin: Option<(&'static str, &'static str, &'static str)>,
}

const LOADS: [Load; 4] = [
    Load {
        label: "nobody watches moves",
        plugin: None,
    },
    Load {
        label: "a query plugin, called each tick",
        plugin: Some((
            "orewyn_test_behaviors",
            "test:bench/rows-0",
            "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
             [queries.players]\nread = [\"host:player/profile\"]\n",
        )),
    },
    Load {
        label: "a plugin reacts to each move",
        plugin: Some((
            "orewyn_test_clients",
            "test:pings",
            "[events.\"orewyn:player/move\"]\nreact = true\n",
        )),
    },
    Load {
        label: "a plugin decides each move",
        plugin: Some((
            "orewyn_test_clients",
            "test:moves",
            "[events.\"orewyn:player/move\"]\nsets = [\"cancel\"]\n",
        )),
    },
];

fn uuid(i: usize) -> Uuid {
    Uuid::from_u128(i as u128 + 1)
}

fn host(load: &Load) -> (Headless, std::path::PathBuf) {
    let dir = temp("load");
    if let Some((package, id, extra)) = load.plugin {
        let perms = if package == "orewyn_test_clients" {
            CLIENT_PERMS
        } else {
            ""
        };
        let manifest =
            format!("id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{perms}{extra}");
        std::fs::write(
            dir.join("p.wasm"),
            orewyn::plugin::wasm_with_manifests(&wasm(package), &manifest),
        )
        .unwrap();
    }
    (headless(&dir, Path::new(""), 1_000_000), dir)
}

fn join(h: &Headless, players: usize) -> Vec<Fed> {
    (0..players)
        .map(|i| {
            h.link.feed(Input::Joined {
                saved: None,
                profile: PlayerProfile {
                    uuid: uuid(i),
                    name: format!("p{i}"),
                },
                connection: ConnectionInfo {
                    protocol: 0,
                    host: "bench".to_owned(),
                    port: 0,
                    remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
                    client: orewyn::model::ClientInfo::default(),
                    operator: 0,
                },
            })
        })
        .collect()
}

/// Every player moves once, to a position that no plugin of [`LOADS`] cancels, and the
/// commands of the last tick leave the queues.
fn act(h: &Headless, queues: &mut [Fed], tick: usize) {
    let x = (tick % 1_000) as f64 * 0.01;
    for (i, queue) in queues.iter_mut().enumerate() {
        let to = Movement {
            position: Some([x, 64.0, i as f64]),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        };
        let action = Acted::new(uuid(i), ClientAction::Move(to)).unwrap();
        let _ = h.link.feed(Input::Acted(action));
        if let Fed::Commands(commands) = queue {
            while commands.try_recv().is_ok() {}
        }
    }
}

fn median_tick(load: &Load, players: usize) -> Duration {
    let (mut h, dir) = host(load);
    let mut queues = join(&h, players);
    let mut ticks = Vec::with_capacity(TICKS);
    for tick in 0..WARM_UP + TICKS {
        act(&h, &mut queues, tick);
        let took = step(&mut h);
        if tick >= WARM_UP {
            ticks.push(took);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    ticks.sort();
    ticks[TICKS / 2]
}

fn main() {
    println!("the tick under load, each player moves once a tick:");
    for load in &LOADS {
        for players in [100_usize, 1_000] {
            let tick = median_tick(load, players);
            println!(
                "  {:<34} {players:>5} players: {:>8.1} us a tick, {:>5.2} us a move",
                load.label,
                tick.as_nanos() as f64 / 1e3,
                tick.as_nanos() as f64 / 1e3 / players as f64
            );
        }
    }
}
