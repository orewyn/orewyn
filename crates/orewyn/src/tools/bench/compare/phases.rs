//! What one side does in one round: start cold, join, fly, take more players,
//! idle, stop, start again.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::Options;
use super::report::{Comparison, Side};
use super::server::Server;
use super::setup::{self, Setup};
use super::viewer::Viewer;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::runner::{read_lines, unix_ms};
use crate::tools::bench::swarm::quantile;

/// Time for the last joins to settle before the idle window.
const SETTLE: Duration = Duration::from_secs(5);
/// The idle window: the vanilla server reports its last 100 ticks.
const IDLE: Duration = Duration::from_secs(10);
/// Gamerules that switch off what orewyn does not simulate yet.
const RULES: [&str; 7] = [
    "gamerule respawn_radius 0",
    "gamerule spawn_mobs false",
    "gamerule spawn_patrols false",
    "gamerule spawn_wandering_traders false",
    "gamerule random_tick_speed 0",
    "gamerule advance_time false",
    "gamerule advance_weather false",
];

/// Runs vanilla and then orewyn once, around the same spawn chunk.
///
/// # Errors
///
/// Fails if a side cannot start or a player cannot play.
pub async fn round(
    root: &Path,
    options: &Options,
    orewyn: &Path,
    work: &Path,
    n: u32,
    out: &mut Comparison,
) -> Result<(), BenchError> {
    let dir = work.join(format!("{}-{n}", std::process::id()));
    let vanilla_dir = dir.join("vanilla");
    let setup = setup::vanilla(options, &vanilla_dir)?;
    let spawn = run(Side::Vanilla, setup, options, &vanilla_dir, out).await?;
    let orewyn_dir = dir.join("orewyn");
    let setup = setup::orewyn(root, orewyn, options, &orewyn_dir, spawn)?;
    run(Side::Orewyn, setup, options, &orewyn_dir, out).await?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

/// One side, one round. Returns the chunk the first player joined in.
async fn run(
    side: Side,
    mut setup: Setup,
    options: &Options,
    dir: &Path,
    out: &mut Comparison,
) -> Result<(i32, i32), BenchError> {
    let vanilla = side == Side::Vanilla;
    let radius = i32::try_from(options.view_distance.saturating_sub(2)).unwrap_or(0);
    let mut server = Server::start(&mut setup, &dir.join("server.log")).await?;
    out.add(side, "cold-start-s", server.start_s);
    if vanilla {
        for rule in RULES {
            server.command(rule)?;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let (cpu, began) = (server.watch.cpu_ms(), Instant::now());
    let mut first = Viewer::join(server.addr, "Bench0").await?;
    let spawn = first.chunk();
    let view = first.view(radius).await?;
    out.add(side, "first-view-s", (view.square - began).as_secs_f64());
    out.add(side, "full-view-s", (view.last - began).as_secs_f64());
    let chunks = first.seen.len() as f64;
    out.add(side, "view-chunks", chunks);
    let used = server.watch.cpu_ms().saturating_sub(cpu) as f64;
    out.add(side, "view-cpu-ms-per-chunk", used / chunks);

    let (cpu, began) = (server.watch.cpu_ms(), Instant::now());
    first.fly(options.flight_ticks).await?;
    let view = first.view(radius).await?;
    out.add(side, "flight-s", (view.square - began).as_secs_f64());
    let flown = first.seen.len() as f64 - chunks;
    out.add(side, "flight-chunks", flown);
    let used = server.watch.cpu_ms().saturating_sub(cpu) as f64;
    out.add(side, "flight-cpu-ms-per-chunk", used / flown.max(1.0));

    crowd(side, &mut server, first, options, dir, out).await?;
    out.add(
        side,
        "peak-rss-mib",
        server.watch.peak_rss() as f64 / 1_048_576.0,
    );
    server.stop(vanilla).await?;
    let server = Server::start(&mut setup, &dir.join("restart.log")).await?;
    out.add(side, "warm-start-s", server.start_s);
    server.stop(vanilla).await?;
    Ok(spawn)
}

/// More players join the made world; then everyone stands still.
#[expect(
    clippy::disallowed_methods,
    reason = "each of the `options.players` sends once, so the queue has a bound"
)]
async fn crowd(
    side: Side,
    server: &mut Server,
    first: Viewer,
    options: &Options,
    dir: &Path,
    out: &mut Comparison,
) -> Result<(), BenchError> {
    let stop = Arc::new(AtomicBool::new(false));
    let radius = i32::try_from(options.view_distance.saturating_sub(2)).unwrap_or(0);
    let (sender, mut joined) = tokio::sync::mpsc::unbounded_channel();
    let mut players = tokio::task::JoinSet::new();
    players.spawn(first.stay(Arc::clone(&stop)));
    for i in 1..=options.players {
        let (addr, stop, sender) = (server.addr, Arc::clone(&stop), sender.clone());
        players.spawn(async move {
            let began = Instant::now();
            let mut viewer = Viewer::join(addr, &format!("Bench{i}")).await?;
            let view = viewer.view(radius).await?;
            let _ = sender.send(view.square - began);
            viewer.stay(stop).await
        });
    }
    drop(sender);
    let mut times = Vec::new();
    while times.len() < options.players as usize {
        match joined.recv().await {
            Some(t) => times.push(t),
            None => break,
        }
    }
    out.add(side, "warm-join-s", quantile(&times, 500).as_secs_f64());
    tokio::time::sleep(SETTLE).await;
    let (cpu, from) = (server.watch.cpu_ms(), unix_ms());
    tokio::time::sleep(IDLE).await;
    let used = server.watch.cpu_ms().saturating_sub(cpu) as f64;
    out.add(side, "idle-cpu-ms-per-s", used / IDLE.as_secs_f64());
    ticks(side, server, dir, from, out).await?;
    stop.store(true, Ordering::Relaxed);
    while let Some(done) = players.join_next().await {
        done.map_err(|e| BenchError::Instance(e.to_string()))??;
    }
    Ok(())
}

/// The tick times of the idle window: from the metrics file of orewyn, from
/// `tick query` for vanilla.
async fn ticks(
    side: Side,
    server: &mut Server,
    dir: &Path,
    from_ms: u64,
    out: &mut Comparison,
) -> Result<(), BenchError> {
    let (p50, p99) = if side == Side::Vanilla {
        server.command("tick query")?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let line = server.last_line("Percentiles:").unwrap_or_default();
        let at = |key: &str| {
            percentile(&line, key)
                .ok_or_else(|| BenchError::Instance(format!("no {key} in `tick query`: {line:?}")))
        };
        (at("P50: ")?, at("P99: ")?)
    } else {
        let text = std::fs::read_to_string(dir.join("metrics.jsonl"))?;
        let ticks: Vec<Duration> = read_lines(&text)
            .iter()
            .filter(|l| l.unix_ms > from_ms)
            .flat_map(|l| l.tick_ns.iter().copied().map(Duration::from_nanos))
            .collect();
        let ms = |p| quantile(&ticks, p).as_secs_f64() * 1000.0;
        (ms(500), ms(990))
    };
    out.add(side, "tick-p50-ms", p50);
    out.add(side, "tick-p99-ms", p99);
    Ok(())
}

/// The number of milliseconds after `key`, such as `P50: 0.2ms`.
fn percentile(line: &str, key: &str) -> Option<f64> {
    let rest = line.split_once(key)?.1;
    rest.split_once("ms")?.0.parse().ok()
}
