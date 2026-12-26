//! The `orewyn-bench` command line.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::print_stdout,
    reason = "the reports are the output of this command"
)]

#[path = "compare_cli.rs"]
mod cli;

use anyhow::{Context as _, bail};
use orewyn::tools::bench::baseline::{Baseline, fingerprint};
use orewyn::tools::bench::curves_file::Curves;
use orewyn::tools::bench::library::{Library, find_root};
use orewyn::tools::bench::runner::{Build, Runner};
use orewyn::tools::bench::{analysis, gate_run, reaction, report, speedup, suite};

const USAGE: &str = "usage: orewyn-bench <command>

  list                           the scenarios
  gate                           the commit gate: curves, codecs and baseline margins
  full [--accept]                every scenario at its full sizes; --accept writes the baseline
  run <scenario|all> [options]   run a scenario and print its growth curves
      --gate                     the gate sizes, short runs and the build of the gate
      --sizes 8,16,32            these sizes instead of the scenario's
      --repeats <n>              runs of each size
      --verify-codecs            check that each packet encodes again unchanged
  reaction <address> [--digs n]  how long a second player waits to see a broken block, on a
                                 running creative instance in offline mode
  compare --jar <file> --template <dir> [options]
                                 orewyn and the vanilla server side by side (`cargo xtask compare`)
      --java <cmd> --heap 2G --rounds 3 --view-distance 8 --players 8 --flight-ticks 128
      --server-cores 0-2 --player-cores 3, or --no-pin
      --require-target           fail below the target ratio, not only below a floor";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = find_root()?;
    let lib = Library::load(&root)?;
    match args.first().map(String::as_str) {
        Some("list") => {
            for s in lib.scenarios.values() {
                println!("{:<24} {}", s.id, s.stressor);
            }
            Ok(())
        }
        Some("run") => run(&root, &lib, &args[1..]).await,
        Some("reaction") => reaction(&args[1..]).await,
        Some("compare") => cli::run(&root, &args[1..]).await,
        Some("gate") => gate(&root, &lib).await,
        Some("full") => full(&root, &lib, args.iter().any(|a| a == "--accept")).await,
        _ => bail!("{USAGE}"),
    }
}

async fn reaction(args: &[String]) -> anyhow::Result<()> {
    let addr = args.first().context("reaction needs an address")?.parse()?;
    let digs = match args.iter().position(|a| a == "--digs") {
        Some(i) => args.get(i + 1).context("--digs needs a number")?.parse()?,
        None => 100,
    };
    let times = reaction::measure(addr, digs).await?;
    let at = |percent: usize| times.get(times.len().saturating_sub(1) * percent / 100);
    let (median, high) = (at(50).context("no digs")?, at(95).context("no digs")?);
    println!(
        "{} blocks broken: median {median:.1?}, 95th percentile {high:.1?}",
        times.len()
    );
    Ok(())
}

async fn run(root: &std::path::Path, lib: &Library, args: &[String]) -> anyhow::Result<()> {
    let target = args.first().context("run needs a scenario ID or `all`")?;
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let ids: Vec<&String> = if target == "all" {
        lib.scenarios.keys().collect()
    } else {
        vec![target]
    };
    let gate = args.iter().any(|a| a == "--gate");
    let build = if gate { Build::Gate } else { Build::Shipped };
    let verify = args.iter().any(|a| a == "--verify-codecs");
    for id in ids {
        let mut scenario = lib.scenario(id)?.clone();
        // A second build with the same features does nothing.
        let build = if scenario.speedup {
            Build::Uncounted
        } else {
            build
        };
        let runner = Runner::new(root.to_owned(), build, verify)?;
        if gate {
            scenario = scenario.for_gate();
        }
        if let Some(sizes) = flag("--sizes") {
            scenario.sizes = sizes.split(',').map(str::parse).collect::<Result<_, _>>()?;
        }
        if let Some(n) = flag("--repeats") {
            scenario.repeats = n.parse()?;
        }
        if scenario.speedup {
            let runs = speedup::measure(&runner, lib, &scenario).await?;
            println!("{}", speedup::table(&scenario.id, &runs));
            continue;
        }
        let runs = suite::measure(&runner, lib, &scenario).await?;
        let a = analysis::analyse(&scenario, &runs);
        println!("{}", report::table(&a));
        println!("report: {}", report::write_json(root, &a, &runs)?.display());
    }
    Ok(())
}

async fn gate(root: &std::path::Path, lib: &Library) -> anyhow::Result<()> {
    let curves = Curves::load(&root.join("bench/curves.toml"))?;
    let runner = Runner::new(root.to_owned(), Build::Gate, true)?;
    let baseline = Baseline::load(root, &fingerprint())?;
    let run = gate_run::run_gate(&runner, lib, &curves, baseline.as_ref()).await?;
    for a in &run.analyses {
        println!("{}", report::table(a));
    }
    for note in &run.verdict.notes {
        println!("note: {note}");
    }
    println!("the gate took {:.0} s (the build excluded)", run.seconds);
    for f in &run.verdict.failures {
        println!("FAIL: {f}");
    }
    for f in &run.verdict.invalid {
        println!("INVALID: {f}");
    }
    if !run.verdict.failures.is_empty() {
        bail!("the bench gate failed");
    }
    if !run.verdict.invalid.is_empty() {
        println!(
            "the bench gate has no verdict: the swarm was the bottleneck; free the machine and try again"
        );
        std::process::exit(2);
    }
    Ok(())
}

async fn full(root: &std::path::Path, lib: &Library, accept: bool) -> anyhow::Result<()> {
    let runner = Runner::new(root.to_owned(), Build::Shipped, true)?;
    let gate = accept
        .then(|| Runner::new(root.to_owned(), Build::Gate, true))
        .transpose()?;
    let (baseline, analyses) = gate_run::run_full(&runner, lib, gate.as_ref()).await?;
    for a in &analyses {
        println!("{}", report::table(a));
    }
    if let Some(baseline) = baseline {
        println!("baseline written: {}", baseline.save(root)?.display());
    }
    Ok(())
}
