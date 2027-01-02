//! A generator plugin makes chunks on spare copies, also while its own copy is locked.
#![expect(clippy::indexing_slicing, reason = "a test")]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant, SystemTime};

use crate::kernel::{SharedHandles, WorldLimits, Worlds};
use crate::plugin::contracts::{DynContract, Registry, Value};
use orewyn_model::clock::{Clock as _, ManualClock};
use orewyn_shared::world::codec::{encode_chunk, encode_neighbours, encode_world};
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, Dimension, Formats, Strategy};
use wasmtime::component::Component;

use crate::plugin::host::cell::Cell;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::provider::WasmProvider;
use crate::plugin::host::start::{Env, code};

const CONTRACT: &str = "orewyn:world-gen/api";

/// `test:flat` as the provider of the world generation contract, and a handle of a world.
fn flat() -> (Arc<WasmProvider>, Value) {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_flat.wasm");
    let bytes = std::fs::read(package).expect("test:flat: run `cargo xtask plugins`");
    let manifests = crate::plugin::manifests_from_wasm(&bytes).expect("a manifest");
    let limits = crate::config::Config::from_toml("")
        .expect("defaults")
        .plugin_limits;
    let engine = HostEngine::new(4, Path::new("")).expect("an engine");
    let handles = SharedHandles::new();
    let world = handles.ensure_world("orewyn:world");
    let worlds = Arc::new(Worlds::new(
        handles.clone(),
        "orewyn:world".to_owned(),
        WorldLimits {
            max_worlds: 1,
            entities: 1024,
        },
    ));
    let report = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/reports/blocks.json"),
    )
    .expect("the block report: run `cargo xtask extract-data`");
    let blocks = BlockRegistry::from_report(&report).expect("a block report");
    worlds.set_block_registry(Arc::new(blocks));
    let registry = Arc::new(Registry::new(Arc::new(handles)));
    let services = Arc::new(crate::plugin::host::HostServices::default());
    let env = Env {
        links: crate::plugin::host::linker::Links::default(),
        engine: &engine,
        limits,
        raised: &std::collections::BTreeSet::new(),
        registry: &registry,
        worlds: &worlds,
        born: None,
        state_max: 0,
        services: &services,
    };
    let component = Component::new(engine.engine(), &bytes).expect("compiles");
    let shared = code(
        &env,
        &component,
        &Arc::new(manifests[0].clone()),
        Arc::default(),
    )
    .expect("links");
    let cell = Cell::new(shared, Arc::default(), None).expect("starts");
    let spares = Arc::clone(&cell.spares);
    let provider = WasmProvider {
        cell: Arc::new(Mutex::new(cell)),
        spares,
        contract: CONTRACT.to_owned(),
        version: crate::plugin::contracts::generated::orewyn_world_gen_api::INFO
            .version
            .to_owned(),
    };
    (Arc::new(provider), Value::Handle(world))
}

fn about() -> Value {
    Value::Bytes(encode_world(&WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 7,
        structures: true,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
    }))
}

fn generate_args(world: &Value) -> Vec<Value> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let chunk = Chunk::empty(
        ChunkPos { x: 3, z: -2 },
        Dimension::OVERWORLD,
        formats,
        0,
        0,
    );
    vec![
        world.clone(),
        about(),
        Value::Bytes(encode_chunk(&chunk)),
        Value::U8(orewyn_shared::world::Status::Features as u8),
        Value::Bytes(encode_neighbours(&[])),
    ]
}

#[test]
fn spares_answer_a_generator_and_leave_the_own_copy_to_the_ticks() {
    let (provider, world) = flat();
    // As a tick that is calling the plugin does.
    let held = provider.cell.lock().expect("the cell");
    let made = provider
        .call("generate", generate_args(&world))
        .expect("a spare answers");
    let again = provider.call("generate", generate_args(&world));
    assert_eq!(again.as_ref(), Ok(&made));
    assert_eq!(provider.spares.idle(), 1, "the spare is used again");
    // Every call of a generator is pure, so a spare answers it too.
    let other = provider.call("statuses", vec![world.clone(), about()]);
    assert!(other.is_ok(), "{other:?}");
    provider.spares.close();
    let closed = provider.call("generate", generate_args(&world));
    assert!(closed.is_err(), "no spare after the plugin is off");
    drop(held);
    let own = provider.call("generate", generate_args(&world));
    assert_eq!(own.as_ref(), Ok(&made), "the own copy makes the same bytes");
    assert_eq!(provider.spares.idle(), 0);
}

#[test]
fn what_one_copy_puts_in_the_shared_cache_is_computed_once_on_four_threads() {
    let (provider, world) = flat();
    let cache = Arc::clone(&provider.cell.lock().expect("the cell").shared.cache);
    let start = std::sync::Barrier::new(4);
    let chunks: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    provider.call("generate", generate_args(&world))
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(chunks[0].is_ok(), "{:?}", chunks[0]);
    assert!(chunks.iter().all(|chunk| *chunk == chunks[0]));
    assert_eq!(cache.puts(), 1);
    // `test:flat` leaves this claim to the end of the call.
    let holder = crate::plugin::host::shared_cache::next_holder();
    assert!(
        cache.claim(holder, b"left"),
        "the claim ended with its call"
    );
}

fn resting<T>(thread: ThreadId, since: Instant, copy: T) -> super::Resting<T> {
    super::Resting {
        thread,
        since,
        copy,
    }
}

#[test]
fn a_thread_gets_the_spare_that_it_used_last() {
    let other = std::thread::spawn(|| std::thread::current().id())
        .join()
        .unwrap();
    let own = std::thread::current().id();
    let now = ManualClock::new(SystemTime::UNIX_EPOCH).now();
    let mut idle = vec![resting(own, now, 'a'), resting(other, now, 'b')];
    assert_eq!(super::take(&mut idle, own), Some('a'));
    assert_eq!(super::take(&mut idle, own), Some('b'));
    assert_eq!(super::take(&mut idle, own), None);
}

#[test]
fn spares_that_rest_too_long_are_dropped_but_for_the_one_used_last() {
    let clock = ManualClock::new(SystemTime::UNIX_EPOCH);
    let thread = std::thread::current().id();
    let mut idle = Vec::new();
    for copy in ['a', 'b', 'c'] {
        idle.push(resting(thread, clock.now(), copy));
        clock.advance(Duration::from_secs(1));
    }
    let copies =
        |spares: &[super::Resting<char>]| spares.iter().map(|s| s.copy).collect::<Vec<_>>();
    assert_eq!(
        copies(&super::expired(&mut idle, clock.now())),
        Vec::<char>::new()
    );
    clock.advance(super::IDLE);
    assert_eq!(copies(&super::expired(&mut idle, clock.now())), ['a', 'b']);
    assert_eq!(copies(&idle), ['c']);
}

#[test]
fn each_call_into_a_plugin_has_the_next_number() {
    let (provider, world) = flat();
    let number = || {
        let cell = provider.cell.lock().expect("the cell");
        cell.copy.as_ref().map(|c| c.store.data().caller.call)
    };
    assert_eq!(number(), Some(0));
    for expected in 1..=2 {
        let answer = provider.call_waiting("statuses", vec![world.clone(), about()]);
        answer.expect("the statuses");
        assert_eq!(number(), Some(expected));
    }
}
