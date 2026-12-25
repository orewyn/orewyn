//! `cargo xtask locate-record`: build the blocks of `crates/orewyn/tests/locate/cases.json` in the
//! vanilla server, ask `locate poi` each query and commit vanilla's answers (ADR 0680).

use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use crate::reference::server::Server;
use crate::vanilla::Recorder;

const TESTS: &str = "crates/orewyn/tests/locate";

pub fn run(args: &[String]) -> Result<()> {
    let flat = "level-type=minecraft\\:flat\n";
    let mut recorder = Recorder::start(args, "locate", TESTS, flat)?;
    let answers = record(&mut recorder.server, &recorder.cases);
    recorder.finish(answers)
}

/// Places the blocks and returns what vanilla answers to each query.
fn record(server: &mut Server, cases: &Value) -> Result<Vec<String>> {
    let place = cases["place"].as_array().context("no `place`")?;
    for block in place {
        server.command(&format!("forceload add {} {}", block[0], block[2]))?;
    }
    std::thread::sleep(Duration::from_secs(5));
    for block in place {
        let state = block[3].as_str().context("a block without a state")?;
        let line = format!(
            "setblock {} {} {} {state} strict",
            block[0], block[1], block[2]
        );
        let reply = server.reply(&line)?;
        ensure!(
            reply.iter().any(|l| l.contains("Changed the block")),
            "{line}: {reply:?}"
        );
    }
    let queries = cases["queries"].as_array().context("no `queries`")?;
    queries
        .iter()
        .map(|query| {
            let from = &query["from"];
            let kind = query["type"].as_str().context("a query without a type")?;
            let line = format!(
                "execute positioned {} {} {} run locate poi {kind}",
                from[0], from[1], from[2]
            );
            let reply = server.reply(&line)?;
            let said = |line: &String| {
                let at = ["The nearest", "Could not"]
                    .iter()
                    .find_map(|s| line.find(s));
                at.map(|at| line[at..].to_owned())
            };
            reply
                .iter()
                .find_map(said)
                .with_context(|| format!("{line}: no answer in {reply:?}"))
        })
        .collect()
}
