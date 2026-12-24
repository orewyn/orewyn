//! The `compare` command of `orewyn-bench`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use orewyn::tools::bench::compare::{Options, compare};

fn value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == name)?;
    args.get(at + 1).map(String::as_str)
}

fn number(args: &[String], name: &str, default: u32) -> anyhow::Result<u32> {
    value(args, name).map_or(Ok(default), |v| {
        v.parse()
            .with_context(|| format!("{name} {v:?} is not a number"))
    })
}

/// `--server-cores` and `--player-cores`; by default the players get the last
/// core and the server the others, when there are four or more.
fn cores(args: &[String]) -> Option<(String, String)> {
    if args.iter().any(|a| a == "--no-pin") {
        return None;
    }
    let n = std::thread::available_parallelism().map_or(1, usize::from);
    let server = value(args, "--server-cores").map(str::to_owned);
    let players = value(args, "--player-cores").map(str::to_owned);
    if n < 4 && (server.is_none() || players.is_none()) {
        return None;
    }
    Some((
        server.unwrap_or_else(|| format!("0-{}", n - 2)),
        players.unwrap_or_else(|| (n - 1).to_string()),
    ))
}

fn options(args: &[String]) -> anyhow::Result<Options> {
    let path = |name: &str| -> anyhow::Result<PathBuf> {
        let v = value(args, name).with_context(|| format!("compare needs {name}"))?;
        Ok(std::path::absolute(v)?)
    };
    Ok(Options {
        jar: path("--jar")?,
        template: path("--template")?,
        java: value(args, "--java").unwrap_or("java").to_owned(),
        heap: value(args, "--heap").unwrap_or("2G").to_owned(),
        rounds: number(args, "--rounds", 3)?,
        view_distance: number(args, "--view-distance", 8)?,
        players: number(args, "--players", 8)?,
        flight_ticks: number(args, "--flight-ticks", 128)?,
        cores: cores(args),
        require_target: args.iter().any(|a| a == "--require-target"),
    })
}

pub async fn run(root: &Path, args: &[String]) -> anyhow::Result<()> {
    let (comparison, verdict) = compare(root, &options(args)?).await?;
    println!("{}", comparison.table());
    for line in &verdict.standing {
        println!("{line}");
    }
    for line in &verdict.below_floor {
        println!("FAIL: {line}");
    }
    if !verdict.passed() {
        bail!("the comparison with vanilla failed");
    }
    Ok(())
}
