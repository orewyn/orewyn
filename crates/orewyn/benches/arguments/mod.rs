//! The host calls of the `calls` benchmark that take or give numbers.

use std::hint::black_box;
use std::time::{Duration, Instant};

use orewyn::model::{ConnectionInfo, Input, PlayerProfile};
use orewyn::plugin::contracts::ContractError;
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
