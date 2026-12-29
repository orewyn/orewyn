//! Benchmark of a world move in the kernel, with a native plugin so that the
//! number is the cost of the kernel and not of WebAssembly: from a plugin's
//! `move-player` to the respawn in the player's queue, at the 50 ms tick. Run
//! with `cargo bench -p orewyn --bench kernel_worlds`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::panic,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use common::{join_rx, manifest, parts_full, plugin};
use orewyn::kernel::{EventSettings, Kernel, Sender, TickOutput, Worlds};
use orewyn::model::{PlayerCommand, WorldInfo, WorldSet};

/// A query, so that the kernel calls the plugin also in a tick with no events.
const CALLED: &str = "[permissions]\nrequest = [\"host:players/read\"]\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\n";

/// Worlds `t:w0` to `t:w{n-1}`; players join the first.
fn worlds(n: usize) -> WorldSet {
    let worlds = (0..n)
        .map(|i| WorldInfo {
            id: format!("t:w{i}"),
            spawn: (0.5, 64.0, 0.5),
            rotation: [0.0; 2],
        })
        .collect();
    WorldSet {
        hardcore: BTreeSet::new(),
        default: "t:w0".to_owned(),
        max: n,
        worlds,
    }
}

/// A plugin that moves the player to the other world when `armed`, and notes
/// when it asked.
fn move_latency(moves: u32) {
    let cell: Arc<OnceLock<Arc<Worlds>>> = Arc::default();
    let armed: Arc<AtomicBool> = Arc::default();
    let asked: Arc<Mutex<Option<Instant>>> = Arc::default();
    let (w, a, at) = (Arc::clone(&cell), Arc::clone(&armed), Arc::clone(&asked));
    let mut player = None;
    let mut there = false;
    let m = manifest(
        "t:move",
        &format!("{CALLED}[events.\"orewyn:world/player-entered\"]\n"),
    );
    let (slot, _) = plugin(m, move |input| {
        player = input.events.first().map_or(player, |e| Some(e.player));
        if let (Some(worlds), Some(p), true) = (w.get(), player, a.swap(false, Ordering::Relaxed)) {
            there = !there;
            let to = worlds
                .row(if there { "t:w1" } else { "t:w0" })
                .unwrap()
                .handle;
            let by = Sender {
                plugin: "t:move",
                call: 0,
            };
            *at.lock().unwrap() = Some(Instant::now());
            worlds.move_player(&by, p, to, None).unwrap();
        }
        Ok(TickOutput::default())
    });
    let (mut parts, link) = parts_full(vec![slot], worlds(2), 3, EventSettings::default());
    parts.config.tick = Duration::from_millis(50);
    cell.set(Arc::clone(&parts.worlds)).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let mut times = rt.block_on(async {
        let kernel = Kernel::start(parts).unwrap();
        let (_uuid, mut rx) = join_rx(&link, "Ann");
        tokio::time::sleep(Duration::from_millis(200)).await;
        let mut times = Vec::new();
        for _ in 0..moves {
            armed.store(true, Ordering::Relaxed);
            loop {
                if let PlayerCommand::Respawn(_) = rx.recv().await.unwrap() {
                    break;
                }
            }
            times.push(asked.lock().unwrap().unwrap().elapsed());
        }
        kernel.shutdown();
        times
    });
    times.sort();
    let us = |i: usize| times[i].as_secs_f64() * 1e6;
    println!(
        "world move, {moves} moves: median {:.0} us, p95 {:.0} us from the call to the respawn command",
        us(times.len() / 2),
        us(times.len() * 95 / 100)
    );
}

fn main() {
    move_latency(100);
}
