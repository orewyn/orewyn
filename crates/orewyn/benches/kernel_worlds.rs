//! Benchmarks of worlds in the kernel, with native plugins so that the numbers
//! are the cost of the kernel and not of WebAssembly. Run with
//! `cargo bench -p orewyn-kernel --bench worlds`.
//!
//! - Tick time with one world-scope plugin in 1, 10 and 64 worlds, each copy
//!   called every tick.
//! - Bus throughput: a copy sends the most messages that one tick allows to
//!   the copy in another world, at a small and at the largest payload.
//! - World move latency: from a plugin's `move-player` to the respawn in the
//!   player's queue, at the 50 ms tick.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::panic,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../tests/it/kernel/common/mod.rs"]
mod common;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use common::{Native, join_rx, manifest, parts_full, plugin};
use orewyn::kernel::replay::Stepper;
use orewyn::kernel::{
    CopyFactory, EventSettings, Kernel, PluginInstance, ScopeContext, Sender, TickOutput,
    WorldPlugin, Worlds,
};
use orewyn::model::{PlayerCommand, WorldInfo, WorldSet};
use orewyn::plugin::WorldSelect;

/// The limit of `parts_full`, and the default of the config.
const PER_TICK: u32 = 1024;
const TICKS: u32 = 200;
/// A query, so that the kernel calls the plugin also in a tick with no events
/// and no messages.
const CALLED: &str = "[permissions]\nrequest = [\"host:players/read\"]\n\
    [queries.players]\nread = [\"host:player/profile\"]\n";

/// Worlds `t:w0` to `t:w{n-1}`; players join the first.
fn worlds(n: usize) -> WorldSet {
    let worlds = (0..n)
        .map(|i| WorldInfo {
            id: format!("t:w{i}"),
            spawn: (0.5, 64.0, 0.5),
        })
        .collect();
    WorldSet {
        hardcore: BTreeSet::new(),
        default: "t:w0".to_owned(),
        max: n,
        worlds,
    }
}

struct Bus {
    worlds: Arc<OnceLock<Arc<Worlds>>>,
    payload: usize,
    send: u32,
    got: Arc<AtomicU64>,
}

impl CopyFactory for Bus {
    fn start(&self, c: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        let (worlds, got) = (Arc::clone(&self.worlds), Arc::clone(&self.got));
        let sends = if c.world == "t:w0" { self.send } else { 0 };
        let payload = vec![0_u8; self.payload];
        Ok(Box::new(Native {
            handler: Box::new(move |input| {
                got.fetch_add(input.messages.len() as u64, Ordering::Relaxed);
                if let Some(w) = worlds.get().filter(|_| sends > 0) {
                    let to = w.row("t:w1").unwrap().handle;
                    let by = Sender {
                        plugin: "t:bus",
                        world: Some("t:w0"),
                        region: 0,
                    };
                    for _ in 0..sends {
                        w.bus_send(&by, to, &payload).unwrap();
                    }
                }
                Ok(TickOutput::default())
            }),
            traps: Arc::default(),
        }))
    }
}

/// Mean time of a tick with a copy in each of `n` worlds, of which the first
/// sends `send` messages of `payload` bytes to the second.
fn mean_tick(n: usize, payload: usize, send: u32) -> Duration {
    let cell: Arc<OnceLock<Arc<Worlds>>> = Arc::default();
    let got: Arc<AtomicU64> = Arc::default();
    let maker = Bus {
        worlds: Arc::clone(&cell),
        payload,
        send,
        got: Arc::clone(&got),
    };
    let m = manifest("t:bus", &format!("[scaling]\nsafe = [\"world\"]\n{CALLED}"));
    let wp = WorldPlugin::new(m, WorldSelect::All, Box::new(maker));
    let (parts, _link) = parts_full(Vec::new(), vec![wp], worlds(n), 3, EventSettings::default());
    cell.set(Arc::clone(&parts.worlds)).unwrap();
    let mut stepper = Stepper::new(parts, false);
    stepper.step();
    let started = Instant::now();
    for _ in 0..TICKS {
        stepper.step();
    }
    let per_tick = started.elapsed() / TICKS;
    // One tick more, so that the last messages arrive.
    stepper.step();
    let expected = u64::from(send) * u64::from(TICKS + 1);
    assert_eq!(
        got.load(Ordering::Relaxed),
        expected,
        "every message arrives"
    );
    per_tick
}

fn copies() {
    for n in [1, 10, 64] {
        let tick = mean_tick(n, 0, 0);
        println!("{n:>2} worlds: {:.1} us a tick", tick.as_secs_f64() * 1e6);
    }
}

fn bus() {
    for payload in [64, 64 * 1024] {
        let idle = mean_tick(2, payload, 0);
        let full = mean_tick(2, payload, PER_TICK);
        let cost = full.saturating_sub(idle);
        println!(
            "bus, {PER_TICK} messages of {payload:>5} B in one tick: {:.3} ms a tick, {:.0} ns a message",
            cost.as_secs_f64() * 1e3,
            cost.as_secs_f64() * 1e9 / f64::from(PER_TICK)
        );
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
                world: None,
                region: 0,
            };
            *at.lock().unwrap() = Some(Instant::now());
            worlds.move_player(&by, p, to, None).unwrap();
        }
        Ok(TickOutput::default())
    });
    let (mut parts, link) = parts_full(
        vec![slot],
        Vec::new(),
        worlds(2),
        3,
        EventSettings::default(),
    );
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
    copies();
    bus();
    move_latency(100);
}
