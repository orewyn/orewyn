//! Benchmark: the time to answer a server list ping with 0, 1 and 10
//! plugins that each set a field. Run with `cargo bench -p orewyn`
//! after `cargo xtask plugins`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::format_collect,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a benchmark prints"
)]

use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

fn manifest(i: usize) -> String {
    // Seven fields can each have one plugin; later plugins subscribe and set nothing.
    let sets = [
        "motd",
        "max",
        "online",
        "version-name",
        "protocol",
        "sample",
        "favicon",
    ]
    .get(i)
    .map_or(String::new(), |f| format!("\"{f}\""));
    format!(
        "id = \"bench:p{i}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [permissions]\nrequest = [\"host:log/write\"]\n\
         [events.\"orewyn:status/ping\"]\nsets = [{sets}]\n"
    )
}

fn stage(n: usize) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orewyn-ping-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wasm = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/wasm32-wasip2/release/orewyn_test_behaviors.wasm");
    let bytes = std::fs::read(wasm).expect("run `cargo xtask plugins` first");
    // One plugin ID for each manifest; `bench:*` IDs have no behaviour and decide nothing,
    // which is the cost of the call itself.
    let all: Vec<String> = (0..n).map(manifest).collect();
    if !all.is_empty() {
        std::fs::write(
            dir.join("p.wasm"),
            orewyn::plugin::wasm_with_manifests(&bytes, &all.join("\n---\n")),
        )
        .unwrap();
    }
    dir
}

#[tokio::main]
async fn main() {
    for n in [0usize, 1, 10] {
        let dir = stage(n);
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
        let approved: String = (0..n)
            .map(|i| format!("[plugins.\"bench:p{i}\"]\npermissions = {{ approved = [\"host:log/write\"] }}\n"))
            .collect();
        let text = format!(
            "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n[plugins]\ndir = {:?}\n{approved}[worlds.\"orewyn:world\"]\n",
            dir.display().to_string()
        );
        let instance = Instance::start(&Config::from_toml(&text).unwrap())
            .await
            .unwrap();
        let mut times = Vec::new();
        for i in 0..200u64 {
            // Pings arrive at any point of the tick, not in step with it.
            tokio::time::sleep(Duration::from_micros(7_000 + (i * 1_913) % 43_000)).await;
            let started = Instant::now();
            let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
            c.status().await.unwrap();
            times.push(started.elapsed());
        }
        times.sort();
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        println!(
            "{n:>2} plugins: median {:.1} ms, p95 {:.1} ms, max {:.1} ms (loaded {})",
            ms(times[times.len() / 2]),
            ms(times[times.len() * 95 / 100]),
            ms(times[times.len() - 1]),
            instance.load_report().loaded.len()
        );
        instance.shutdown().await;
        let _ = std::fs::remove_dir_all(dir);
    }
}
