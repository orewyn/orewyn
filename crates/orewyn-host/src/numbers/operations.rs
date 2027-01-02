//! Backups, pregeneration and the profiler: the functions of `host:instance/backups`,
//! `host:instance/pregeneration` and `host:instance/profiler`.

use std::sync::Arc;

use wasmtime::component::{ComponentType, Lower};

use crate::kernel::{InstanceOp, StartArea};
use crate::model::operations::{Operations, ProfileRow, RunProgress};
use crate::model::pregen::MAX_RADIUS;
use crate::plugin::contracts::ContractError;

use super::{Call, Import};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_worlds::done_unit;

/// The farthest block of a world.
const EDGE: f64 = 30_000_000.0;

#[derive(ComponentType, Lower)]
#[component(record)]
struct Status {
    available: bool,
    running: bool,
    ended: u64,
    last: Option<Result<String, String>>,
    names: Vec<String>,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct Run {
    world: String,
    done: u64,
    total: u64,
    missing: u64,
    paused: bool,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct Row {
    plugin: String,
    #[component(name = "total-micros")]
    total_micros: u64,
    #[component(name = "longest-micros")]
    longest_micros: u64,
    calls: u64,
    #[component(name = "memory-bytes")]
    memory_bytes: u64,
    traps: u32,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct Report {
    ticks: u64,
    rows: Vec<Row>,
}

fn run(run: &RunProgress) -> Run {
    Run {
        world: run.world.clone(),
        done: run.done,
        total: run.total,
        missing: run.missing,
        paused: run.paused,
    }
}

fn row(row: &ProfileRow) -> Row {
    Row {
        plugin: row.plugin.clone(),
        total_micros: row.total_micros,
        longest_micros: row.longest_micros,
        calls: row.calls,
        memory_bytes: row.memory_bytes,
        traps: row.traps,
    }
}

/// What the call reads.
fn read<T>(call: &Call<'_>, of: impl FnOnce(&Operations) -> T) -> T {
    let (worlds, _) = call.by();
    of(&Arc::clone(&worlds.instance_facts()).operations)
}

fn ask(call: &Call<'_>, op: InstanceOp) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    done_unit(worlds.operate(&by, op))
}

pub(super) fn backups(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "start" => import.answer(|call, (): ()| {
            let (available, running) = read(call, |o| (o.backups.available, o.backups.running));
            if !available {
                return Err(failed("this instance makes no backups".to_owned()));
            }
            if running {
                return Err(failed("a backup runs already".to_owned()));
            }
            ask(call, InstanceOp::Backup)
        }),
        "status" => import.answer(|call, (): ()| {
            Ok(read(call, |o| Status {
                available: o.backups.available,
                running: o.backups.running,
                ended: o.backups.ended,
                last: o.backups.last.clone(),
                names: o.backups.names.to_vec(),
            }))
        }),
        _ => return None,
    })
}

/// The run of `world`: whether it is paused, or `None` when there is none.
fn paused(call: &Call<'_>, world: &str) -> Option<bool> {
    read(call, |o| {
        let run = o.runs.iter().find(|r| r.world == world && r.done < r.total);
        run.map(|r| r.paused)
    })
}

fn start(call: &Call<'_>, world: String, area: StartArea) -> Result<(), ContractError> {
    if !read(call, |o| o.savable.contains(&world)) {
        return Err(failed(format!(
            "{world} is not saved, so there is nothing to pregenerate"
        )));
    }
    if let StartArea::AroundSpawn(radius) | StartArea::Around { radius, .. } = area
        && !(1..=MAX_RADIUS).contains(&radius)
    {
        return Err(failed(format!("the radius is 1 to {MAX_RADIUS} blocks")));
    }
    if paused(call, &world).is_some() {
        return Err(failed(format!("{world} is being pregenerated already")));
    }
    ask(call, InstanceOp::Pregenerate { world, area })
}

/// `pause`, `resume` and `cancel`: `fits` says whether the run, paused or not, takes it.
fn steer(
    call: &Call<'_>,
    world: String,
    fits: impl FnOnce(bool) -> bool,
    op: fn(String) -> InstanceOp,
) -> Result<(), ContractError> {
    match paused(call, &world) {
        None => Err(failed(format!("{world} is not being pregenerated"))),
        Some(is) if !fits(is) => {
            let state = if is { "paused" } else { "not paused" };
            Err(failed(format!("the run of {world} is {state}")))
        }
        Some(_) => ask(call, op(world)),
    }
}

pub(super) fn pregeneration(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "start-around-spawn" => import.answer(|call, (world, radius): (String, u32)| {
            start(call, world, StartArea::AroundSpawn(radius))
        }),
        "start-around" => import.answer(|call, (world, x, z, radius): (String, f64, f64, u32)| {
            if ![x, z].iter().all(|at| at.abs() <= EDGE) {
                return Err(failed("that position is out of this world".to_owned()));
            }
            start(call, world, StartArea::Around { x, z, radius })
        }),
        "start-border" => {
            import.answer(|call, (world,): (String,)| start(call, world, StartArea::Border))
        }
        "pause" => import.answer(|call, (world,): (String,)| {
            steer(call, world, |paused| !paused, InstanceOp::Pause)
        }),
        "resume" => import.answer(|call, (world,): (String,)| {
            steer(call, world, |paused| paused, InstanceOp::Resume)
        }),
        "cancel" => import
            .answer(|call, (world,): (String,)| steer(call, world, |_| true, InstanceOp::Cancel)),
        "runs" => import
            .answer(|call, (): ()| Ok(read(call, |o| o.runs.iter().map(run).collect::<Vec<_>>()))),
        _ => return None,
    })
}

pub(super) fn profiler(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "start" => import.answer(|call, (): ()| {
            if read(call, |o| o.profiling) {
                return Err(failed("the profiler runs already".to_owned()));
            }
            ask(call, InstanceOp::StartProfiler)
        }),
        "stop" => import.answer(|call, (): ()| {
            if !read(call, |o| o.profiling) {
                return Err(failed("the profiler is not running".to_owned()));
            }
            ask(call, InstanceOp::StopProfiler)
        }),
        "running" => import.answer(|call, (): ()| Ok(read(call, |o| o.profiling))),
        "report" => import.answer(|call, (): ()| {
            Ok(read(call, |o| {
                o.profile.as_ref().map(|p| Report {
                    ticks: p.ticks,
                    rows: p.rows.iter().map(row).collect(),
                })
            }))
        }),
        _ => return None,
    })
}
