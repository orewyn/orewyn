//! Benchmark: what a hot reload costs. Reports the pause of the tick that
//! applies a reload against the size of the plugin's state, the pause of a
//! component migration against the number of rows, the start time of ten
//! plugins with a cold and a warm compilation cache, and what a periodic
//! save adds to a tick. Run with `cargo bench -p orewyn-host --bench reload`
//! after `cargo xtask plugins`.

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

use common::{headless, ms, orewyn_plugin_manifest, step, temp, wasm};

use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::kernel::replay::{ReloadFile, ReloadRecord};
use orewyn::model::{ConnectionInfo, Input, PlayerProfile};
use orewyn::plugin::host::Headless;

fn pause_by_state() {
    println!("reload pause against the size of the state:");
    for bytes in [1_usize << 10, 1 << 20, 15 << 20] {
        let dir = temp("state");
        let id = format!("test:bench/ballast-{bytes}");
        let manifest = orewyn_plugin_manifest(&id, "");
        let (v1, v2) = (
            wasm("orewyn_test_reload_counter_v1"),
            wasm("orewyn_test_reload_counter_v2"),
        );
        std::fs::write(
            dir.join("p.wasm"),
            orewyn::plugin::wasm_with_manifests(&v1, &manifest),
        )
        .unwrap();
        let mut h = headless(&dir, Path::new(""), 1_000_000);
        let plain = (0..5).map(|_| step(&mut h)).min().unwrap();
        let record = ReloadRecord {
            files: vec![ReloadFile {
                name: "p.wasm".to_owned(),
                bytes: Some(orewyn::plugin::wasm_with_manifests(&v2, &manifest)),
            }],
            config: None,
        };
        h.reload(&record).expect("the reload is built");
        let paused = step(&mut h);
        println!(
            "  {:>9} bytes of state: tick {:.2} ms, plain tick {:.2} ms, pause {:.2} ms",
            bytes,
            ms(paused),
            ms(plain),
            ms(paused.saturating_sub(plain))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn join(h: &mut Headless, n: usize) {
    for i in 0..n {
        let uuid = uuid::Uuid::from_u128(i as u128 + 1);
        let _ = h.link.feed(Input::Joined {
            profile: PlayerProfile {
                uuid,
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
            saved: None,
        });
    }
}

fn pause_by_rows() {
    println!("component migration pause against the number of rows:");
    for rows in [1_usize, 100, 10_000] {
        let dir = temp("rows");
        let v1 = format!(
            "{}[components.\"test:score\"]\nsize = 4\n\
             [queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:score\"]\n",
            orewyn_plugin_manifest("test:scores", "")
        );
        let v2 = format!(
            "{}[components.\"test:score\"]\nsize = 8\nversion = 2\nmigrates-from = [1]\n\
             [queries.scored]\nread = [\"test:score\"]\nread-versions = {{ \"test:score\" = 2 }}\n",
            orewyn_plugin_manifest("test:scores", "")
        );
        std::fs::write(
            dir.join("p.wasm"),
            orewyn::plugin::wasm_with_manifests(&wasm("orewyn_test_reload_components_v1"), &v1),
        )
        .unwrap();
        let mut h = headless(&dir, Path::new(""), 1_000_000);
        join(&mut h, rows);
        for _ in 0..4 {
            step(&mut h);
        }
        let plain = (0..3).map(|_| step(&mut h)).min().unwrap();
        let record = ReloadRecord {
            files: vec![ReloadFile {
                name: "p.wasm".to_owned(),
                bytes: Some(orewyn::plugin::wasm_with_manifests(
                    &wasm("orewyn_test_reload_components_v2"),
                    &v2,
                )),
            }],
            config: None,
        };
        h.reload(&record).expect("the reload is built");
        let paused = step(&mut h);
        println!(
            "  {rows:>6} rows: tick {:.2} ms, plain tick {:.2} ms, pause {:.2} ms",
            ms(paused),
            ms(plain),
            ms(paused.saturating_sub(plain))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn start_time() {
    println!("start of 10 plugins, cold and warm compilation cache:");
    let dir = temp("start");
    let cache = temp("cache");
    let bytes = wasm("orewyn_test_reload_plain_v1");
    for i in 0..10 {
        let m = format!(
            "id = \"test:bench/p{i}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
             [permissions]\nrequest = [\"host:log/write\"]\n"
        );
        std::fs::write(
            dir.join(format!("p{i}.wasm")),
            orewyn::plugin::wasm_with_manifests(&bytes, &m),
        )
        .unwrap();
    }
    for label in ["cold", "warm"] {
        let t = Instant::now();
        let h = headless(&dir, &cache, 100);
        println!("  {label}: {:.0} ms", ms(t.elapsed()));
        drop(h);
        // The cache writes in the background; give it a moment to settle.
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(cache);
}

fn periodic_save() {
    println!("what a periodic save adds to a tick (save every tick against never):");
    for bytes in [1_usize << 10, 1 << 20, 15 << 20] {
        let mut out = Vec::new();
        for every in [1_u64, 1_000_000] {
            let dir = temp("save");
            let m = orewyn_plugin_manifest(&format!("test:bench/ballast-{bytes}"), "");
            std::fs::write(
                dir.join("p.wasm"),
                orewyn::plugin::wasm_with_manifests(&wasm("orewyn_test_reload_counter_v1"), &m),
            )
            .unwrap();
            let mut h = headless(&dir, Path::new(""), every);
            step(&mut h);
            let total: Duration = (0..10).map(|_| step(&mut h)).sum();
            out.push(ms(total) / 10.0);
            let _ = std::fs::remove_dir_all(dir);
        }
        println!(
            "  {bytes:>9} bytes: {:.2} ms with a save, {:.2} ms without",
            out[0], out[1]
        );
    }
}

fn main() {
    pause_by_state();
    pause_by_rows();
    start_time();
    periodic_save();
}
