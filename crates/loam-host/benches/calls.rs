//! Benchmark: one empty contract call through the registry, to a native
//! provider and to a WebAssembly provider. Run with `cargo bench -p loam-host`
//! after `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a benchmark prints"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::sync::Arc;
use std::time::{Duration, Instant};

use loam_config::{PluginLimits, PluginSettings};
use loam_contracts::generated::test_greeter_api::{self, GreeterApi};
use loam_contracts::{ContractError, Handle};
use loam_host::{Host, Idle, NativeContext, NativeFoundation};
use loam_kernel::PluginInstance;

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

fn limits() -> PluginLimits {
    PluginLimits {
        soft_deadline: Duration::from_millis(5),
        hard_deadline: Duration::from_millis(20),
        memory_mib: 64,
        traps_before_disable: 3,
        max_copies: 256,
        bus_payload_bytes: 65_536,
        bus_messages_per_tick: 1024,
    }
}

fn start(dir: &std::path::Path, natives: Vec<Box<dyn NativeFoundation>>) -> Host {
    let settings = PluginSettings {
        approve_all: false,
        dir: dir.to_path_buf(),
        cache_dir: std::path::PathBuf::new(),
        toggles: BTreeMap::new(),
        approved: BTreeMap::from([(
            "bench:wasm".to_owned(),
            BTreeSet::from(["host:log/write".to_owned()]),
        )]),
        scopes: BTreeMap::new(),
        worlds: BTreeMap::new(),
        bands: BTreeMap::new(),
        preset: loam_config::Preset::None,
        values: std::collections::BTreeMap::new(),
    };
    let (_link, events) = loam_model::edge_channel(8, 8, Duration::from_millis(100));
    Host::start(
        &settings,
        limits(),
        &loam_model::WorldSet::default(),
        natives,
        events,
        Duration::from_millis(50),
        loam_host::PipelineSettings {
            max_players: 20,
            events: &loam_config::EventSettings::default(),
            regions: loam_config::RegionSettings {
                workers: 1,
                ..Default::default()
            },
            reload: loam_config::ReloadSettings::default(),
            config_path: None,
            recording: None,
            chunk_worlds: std::collections::BTreeMap::new(),
            templates: loam_kernel::TemplateWorlds::default(),
            generators: Vec::new(),
        },
    )
    .expect("host starts")
}

fn time(host: &Host, label: &str) {
    let api = test_greeter_api::get(&host.registry()).expect("a provider");
    for _ in 0..1_000 {
        black_box(api.count().unwrap());
    }
    let runs = 200_000u32;
    let started = Instant::now();
    for _ in 0..runs {
        black_box(api.count().unwrap());
    }
    let ns = started.elapsed().as_nanos() as f64 / f64::from(runs);
    println!("{label}: {ns:.0} ns per empty call");
}

fn main() {
    let empty = std::env::temp_dir().join(format!("loam-bench-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let native = start(&empty, vec![Box::new(Native)]);
    time(&native, "native provider  ");
    native.shutdown();

    let wasm = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/target/wasm32-wasip2/release/loam_test_greeter_provider.wasm");
    let manifest = "id = \"bench:wasm\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
        [permissions]\nrequest = [\"host:log/write\"]\n[provides]\n\"test:greeter/api\" = \"1.0.0\"\n";
    let bytes = std::fs::read(&wasm).expect("run `cargo xtask plugins` first");
    std::fs::write(
        empty.join("p.wasm"),
        loam_plugin::wasm_with_manifests(&bytes, manifest),
    )
    .unwrap();
    let host = start(&empty, Vec::new());
    time(&host, "WebAssembly      ");
    host.shutdown();
    let _ = std::fs::remove_dir_all(&empty);
}
