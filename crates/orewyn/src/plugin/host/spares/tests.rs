//! A generator plugin whose own copy is locked still generates, on a spare.
#![expect(clippy::indexing_slicing, reason = "a test")]

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::kernel::{ScopeContext, SharedHandles, WorldLimits, Worlds};
use crate::plugin::contracts::{DynContract, Registry, Value};
use orewyn_shared::world::codec::{encode_chunk, encode_neighbours};
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, Dimension, Formats, Strategy};
use wasmtime::component::Component;

use crate::plugin::host::cell::{Cell, WasmProvider};
use crate::plugin::host::engine::HostEngine;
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
            bus_payload: 0,
            bus_per_tick: 0,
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
        engine: &engine,
        limits,
        raised: &std::collections::BTreeSet::new(),
        registry: &registry,
        worlds: &worlds,
        max_rounds: 1,
        state_max: 0,
        services: &services,
    };
    let component = Component::new(engine.engine(), &bytes).expect("compiles");
    let shared = code(&env, &component, &manifests[0]).expect("links");
    let cell = Cell::new(shared, Arc::default(), ScopeContext::instance()).expect("starts");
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
        Value::S64(7),
        Value::Bytes(encode_chunk(&chunk)),
        Value::U8(orewyn_shared::world::Status::Features as u8),
        Value::Bytes(encode_neighbours(&[])),
    ]
}

#[test]
fn a_generate_call_that_finds_the_copy_busy_runs_on_a_spare_with_the_same_bytes() {
    let (provider, world) = flat();
    let free = provider
        .call("generate", generate_args(&world))
        .expect("the own copy answers");
    assert_eq!(provider.spares.idle(), 0, "a free plugin needs no spare");

    let held = provider.cell.lock().expect("the cell");
    for _ in 0..2 {
        let spare = provider
            .call("generate", generate_args(&world))
            .expect("a spare answers");
        assert_eq!(spare, free);
    }
    assert_eq!(provider.spares.idle(), 1, "the spare is used again");
    // Only `generate` is pure: every other call waits for the plugin's own copy.
    let other = provider.call("statuses", vec![world.clone()]);
    assert!(
        matches!(other, Err(crate::plugin::contracts::ContractError::Busy(_))),
        "{other:?}"
    );
    provider.spares.close();
    let closed = provider.call("generate", generate_args(&world));
    assert!(closed.is_err(), "no spare after the plugin is off");
    drop(held);

    // The reload of a world-scope generator puts a new cell in place of its own copy
    // (ADR 0351). A provider that a world holds must see the spares of the new code.
    let mut cell = provider.cell.lock().expect("the cell");
    let next = Cell::new(
        Arc::clone(&cell.shared),
        Arc::default(),
        cell.context.clone(),
    );
    cell.replace(next.expect("starts"));
    assert!(Arc::ptr_eq(&cell.spares, &provider.spares));
    let after = provider
        .call("generate", generate_args(&world))
        .expect("a spare of the new copy answers");
    assert_eq!(after, free);
}
