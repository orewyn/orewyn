//! The host calls of the `calls` benchmark that take or give numbers, and its chunk.

use std::hint::black_box;
use std::time::{Duration, Instant};

use orewyn::model::{ConnectionInfo, Input, PlayerProfile};
use orewyn::plugin::contracts::ContractError;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use stats_alloc::Region;

use super::GLOBAL;

/// A player who has just joined.
pub fn joined() -> Input {
    Input::Joined {
        saved: None,
        profile: PlayerProfile {
            uuid: uuid::Uuid::from_u128(1),
            name: "p".to_owned(),
        },
        connection: ConnectionInfo {
            protocol: 0,
            host: "bench".to_owned(),
            port: 0,
            remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
            client: orewyn::model::ClientInfo::default(),
            operator: 0,
        },
    }
}

/// As `host_calls`, for a host call that takes or gives numbers. The calls of one
/// contract call stay under what one tick queues.
pub fn argument_calls(scope: &str, label: &str, call: impl Fn(u32) -> Result<u32, ContractError>) {
    const EACH: u32 = 100;
    const RUNS: u32 = 200;
    let measure = |times: u32| {
        let region = Region::new(GLOBAL);
        let mut spent = Duration::ZERO;
        for _ in 0..RUNS {
            let started = Instant::now();
            black_box(call(times).expect("an answer"));
            spent += started.elapsed();
            // The tick takes what was queued.
            std::thread::sleep(Duration::from_millis(1));
        }
        (spent, region.change().allocations)
    };
    measure(EACH);
    let (none, none_allocations) = measure(0);
    let (some, some_allocations) = measure(EACH);
    let calls = f64::from(RUNS * EACH);
    let ns = some.saturating_sub(none).as_nanos() as f64 / calls;
    let allocations = some_allocations.saturating_sub(none_allocations) as f64 / calls;
    println!("{scope:<8} {label:<8}: {ns:.0} ns, {allocations:.2} allocations per call");
}

/// The chunk at the origin, with a floor and some other blocks in its lowest section at y 0.
pub fn floor() -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let pos = ChunkPos { x: 0, z: 0 };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    for i in 0..4_096 {
        if i < 256 || i % 7 == 0 {
            let _ = chunk.set_block(i & 15, i >> 8, (i >> 4) & 15, 1 + (i % 20).unsigned_abs());
        }
    }
    chunk
}
