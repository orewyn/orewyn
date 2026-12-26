//! Benchmark: one empty contract call through the registry, to a native
//! provider and to a WebAssembly provider, and one call to the same
//! WebAssembly provider at instance scope and at world scope, where the
//! registry routes it by handle; then what one host call of the plugin adds,
//! in time and in allocations; and 4,096 block reads of one section through
//! the SDK. Run with `cargo bench -p orewyn --bench calls` after
//! `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a benchmark prints"
)]

mod common;

use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{host, package_bytes, settings, temp, wasm};
use orewyn::kernel::{EntityId, PluginInstance, SharedHandles};
use orewyn::model::{ConnectionInfo, Input, PlayerProfile, WorldSet};
use orewyn::plugin::contracts::generated::test_greeter_api::{self, GreeterApi};
use orewyn::plugin::contracts::generated::test_world_api_api as world_api;
use orewyn::plugin::contracts::{ContractError, Handle, Value};
use orewyn::plugin::host::{Host, Idle, NativeContext, NativeFoundation};
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

struct Greeter;

impl GreeterApi for Greeter {
    fn greet(&self, _: Handle, g: String) -> Result<String, ContractError> {
        Ok(g)
    }

    fn count(&self) -> Result<u32, ContractError> {
        Ok(1)
    }
}

struct Native;

impl NativeFoundation for Native {
    fn manifest(&self) -> &'static str {
        "id = \"bench:native\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
         [provides]\n\"test:greeter/api\" = \"1.0.0\"\n"
    }

    fn start(self: Box<Self>, ctx: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        test_greeter_api::provide(&ctx.registry, ctx.plugin.as_str(), Arc::new(Greeter))
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Idle))
    }
}

fn time(label: &str, mut call: impl FnMut()) {
    for _ in 0..1_000 {
        call();
    }
    let runs = 200_000u32;
    let started = Instant::now();
    for _ in 0..runs {
        call();
    }
    let ns = started.elapsed().as_nanos() as f64 / f64::from(runs);
    println!("{label}: {ns:.0} ns per call");
}

fn empty_call(label: &str, host: &Host) {
    let api = test_greeter_api::get(&host.registry()).expect("a provider");
    time(label, || {
        black_box(api.count().unwrap());
    });
}

fn start(dir: &std::path::Path, natives: Vec<Box<dyn NativeFoundation>>) -> Host {
    host(
        &settings(dir, std::path::Path::new("")),
        &WorldSet::default(),
        natives,
    )
}

fn stage(dir: &std::path::Path, component: &str, manifest: &str) {
    std::fs::write(
        dir.join("p.wasm"),
        orewyn::plugin::wasm_with_manifests(&wasm(component), manifest),
    )
    .unwrap();
}

/// `answer-for(world)` to the same component at instance scope (one copy) and
/// at world scope (the registry routes the call to the copy of the world).
fn scoped(scope: &str) {
    let dir = temp(scope);
    let manifest = "id = \"bench:api\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
        [scaling]\nsafe = [\"instance\", \"world\"]\n\
        [permissions]\nrequest = [\"host:log/write\", \"host:worlds/read\", \"host:entities/write\", \"host:players/state\"]\n[provides]\n\"test:world-api/api\" = \"1.0.0\"\n";
    stage(&dir, "orewyn_test_world_api_provider", manifest);
    let mut settings = settings(&dir, std::path::Path::new(""));
    settings.scopes = BTreeMap::from([("bench:api".to_owned(), scope.to_owned())]);
    let (link, events) = orewyn::model::edge_channel(8, 8, Duration::from_millis(100));
    let host = Host::start(
        &settings,
        common::limits(),
        &common::one_world(),
        Vec::new(),
        events,
        Duration::from_millis(50),
        common::pipeline(
            orewyn::config::ReloadSettings::default(),
            &orewyn::config::EventSettings::default(),
        ),
    )
    .expect("host starts");
    let api = world_api::get(&host.registry()).expect("a provider");
    // A new handle table gives the first world the handle that the host gave it.
    let world = SharedHandles::new().ensure_world("bench:w");
    // The kernel thread makes the world copies at its start.
    let waited = Instant::now();
    while api.answer_for(world).is_err() && waited.elapsed().as_secs() < 5 {
        std::thread::yield_now();
    }
    time(&format!("{scope:<8} scope    "), || {
        black_box(api.answer_for(black_box(world)).expect("an answer"));
    });
    host_calls(scope, api.as_ref(), world);
    let _player = link.feed(joined());
    // The first player's handle follows the world's in a new table.
    let table = SharedHandles::new();
    let _ = table.ensure_world("bench:w");
    let who = table.ensure(EntityId(1));
    while api.health(who, 1).is_err() && waited.elapsed().as_secs() < 10 {
        std::thread::yield_now();
    }
    argument_calls(scope, "teleport", |times| api.moves(world, times));
    argument_calls(scope, "vitals", |times| api.health(who, times));
    host.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

/// What one `host:worlds/read.player-count` adds to a contract call: the time,
/// and the allocations of the host, from calls that make 0 and 1,000 of them.
fn host_calls(scope: &str, api: &dyn world_api::WorldApiApi, world: Handle) {
    const EACH: u32 = 1_000;
    let measure = |times: u32| {
        let region = Region::new(GLOBAL);
        let started = Instant::now();
        for _ in 0..200 {
            black_box(api.players(black_box(world), times).expect("a count"));
        }
        (started.elapsed(), region.change().allocations)
    };
    measure(EACH);
    let (none, none_allocations) = measure(0);
    let (some, some_allocations) = measure(EACH);
    let calls = f64::from(200 * EACH);
    let ns = some.saturating_sub(none).as_nanos() as f64 / calls;
    let allocations = some_allocations.saturating_sub(none_allocations) as f64 / calls;
    println!("{scope:<8} host call: {ns:.0} ns, {allocations:.2} allocations per call");
}

fn joined() -> Input {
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
fn argument_calls(scope: &str, label: &str, call: impl Fn(u32) -> Result<u32, ContractError>) {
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

/// 4,096 reads of the blocks of one section by a plugin on the SDK: with `block`,
/// which copies the section once, and with a host call for each.
fn block_reads() {
    const READS: u32 = 4_096;
    let dir = temp("sections");
    std::fs::write(dir.join("p.wasm"), package_bytes("orewyn_test_sections")).unwrap();
    let settings = settings(&dir, std::path::Path::new(""));
    let host = host(&settings, &common::one_world(), Vec::new());
    host.worlds()
        .publish_chunks("bench:w", [Arc::new(floor())], &[]);
    let api = host
        .registry()
        .dynamic("test:sections/api")
        .expect("a provider");
    let read = |count: u32, one_call_each: bool| {
        let args = vec![
            Value::Str("bench:w".to_owned()),
            Value::U32(count),
            Value::Bool(one_call_each),
        ];
        api.call("read", args).expect("an answer")
    };
    assert_eq!(read(READS, false), read(READS, true));
    for (label, one_call_each) in [("by section ", false), ("one by one ", true)] {
        let per = |count: u32| {
            let started = Instant::now();
            for _ in 0..1_000 {
                black_box(read(count, one_call_each));
            }
            started.elapsed().as_secs_f64() * 1e6 / 1_000.0
        };
        per(READS);
        let (none, one, all) = (per(0), per(1), per(READS));
        println!(
            "{READS} block reads {label}: {:.1} µs; 1 read: {:.2} µs",
            all - none,
            one - none
        );
    }
    host.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

/// The chunk at the origin, with a floor and some other blocks in its lowest section at y 0.
fn floor() -> Chunk {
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

fn main() {
    block_reads();
    let dir = temp("calls");
    let native = start(&dir, vec![Box::new(Native)]);
    empty_call("native provider  ", &native);
    native.shutdown();

    let manifest = "id = \"bench:wasm\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
        [permissions]\nrequest = [\"host:log/write\"]\n[provides]\n\"test:greeter/api\" = \"1.0.0\"\n";
    stage(&dir, "orewyn_test_greeter_provider", manifest);
    let host = start(&dir, Vec::new());
    empty_call("WebAssembly      ", &host);
    host.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    for scope in ["instance", "world"] {
        scoped(scope);
    }
}
