//! Benchmark: where the goals and brains of a plugin's mobs run (ADR i0205). The same herd
//! ticks natively and inside the test plugin `test:ai`. Run with
//! `cargo bench -p orewyn --bench ai` after `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::unchecked_time_subtraction,
    reason = "a benchmark prints"
)]

extern crate alloc;

#[allow(
    redundant_imports,
    reason = "the file is also built without std, where `Vec` needs its import"
)]
#[path = "../../../test/plugins/ai/src/herd.rs"]
mod herd;

mod common;

use std::hint::black_box;
use std::time::{Duration, Instant};

use herd::Herd;
use orewyn::model::{ClientInfo, ConnectionInfo, StatusRequest, StatusView, Text, WorldSet};
use orewyn::plugin::host::Host;

const MOBS: u32 = 10_000;
const TICKS: u32 = 200;

fn native(mut herd: Herd) -> f64 {
    for tick in 0..20 {
        black_box(herd.tick(tick));
    }
    let start = Instant::now();
    for tick in 20..20 + TICKS {
        black_box(herd.tick(tick));
    }
    start.elapsed().as_nanos() as f64 / f64::from(TICKS * MOBS)
}

fn ping(host: &str) -> StatusRequest {
    StatusRequest {
        connection: ConnectionInfo {
            protocol: 1,
            host: host.to_owned(),
            port: 25565,
            remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
            client: ClientInfo::default(),
            operator: 0,
        },
        online: 0,
        defaults: StatusView {
            motd: Text::plain("bench"),
            version_name: String::new(),
            protocol: 1,
            online: 0,
            max: 20,
            sample: Vec::new(),
            favicon: None,
        },
    }
}

/// The same herds inside the plugin: the kernel thread's busy time for each ping, and the
/// linear memory of the plugin in MiB after the herd is made.
fn wasm() {
    let dir = common::temp("ai");
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_ai.wasm");
    std::fs::copy(from, dir.join("ai.wasm")).expect("run `cargo xtask plugins` first");
    let (link, events) = orewyn::model::edge_channel(8, 8, Duration::from_secs(30));
    let host = Host::start(
        &common::settings(&dir, &dir.join("cache")),
        common::limits(),
        &WorldSet::default(),
        Vec::new(),
        events,
        Duration::from_millis(50),
        common::pipeline(
            orewyn::config::ReloadSettings::default(),
            &orewyn::config::EventSettings::default(),
        ),
    )
    .expect("host starts");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let stats = host.stats();
    rt.block_on(async {
        for kind in ["goals", "brains"] {
            let herd = format!("{kind}:{MOBS}");
            let mut last = String::new();
            for _ in 0..20 {
                last = link
                    .status(ping(&herd))
                    .await
                    .version_name
                    .unwrap_or_default();
            }
            let before = stats.busy();
            for _ in 0..TICKS {
                black_box(link.status(ping(&herd)).await);
            }
            let each = (stats.busy() - before).as_nanos() as f64 / f64::from(TICKS * MOBS);
            let pages: f64 = last
                .split(' ')
                .nth(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(0.0);
            println!(
                "  {kind}, WebAssembly: {each:>7.1} ({:.1} MiB)",
                pages / 16.0
            );
        }
    });
    host.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

fn main() {
    println!("{MOBS} mobs, {TICKS} ticks, ns for each mob and tick:");
    println!("  goals, native:  {:>7.1}", native(Herd::goals(MOBS)));
    println!("  brains, native: {:>7.1}", native(Herd::brains(MOBS)));
    wasm();
}
