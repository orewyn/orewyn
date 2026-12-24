//! `cargo xtask locate-record`: build the blocks of `crates/orewyn/tests/locate/cases.json` in the
//! vanilla server, ask `locate poi` each query and commit vanilla's answers (ADR 0680).

use std::fs;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

const TESTS: &str = "crates/orewyn/tests/locate";

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let version = flag_value(args, "--version").map_or_else(
        || crate::reference::target_version(&root),
        |v| Ok(v.to_owned()),
    )?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let tests = root.join(TESTS);
    let cases: Value = serde_json::from_str(&fs::read_to_string(tests.join("cases.json"))?)?;
    let cache = root.join(".cache");
    let dir = cache.join(format!("locate-{version}"));
    // A fresh world: nothing of an earlier run is left.
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    let jar = cache.join(format!("server-{version}.jar"));
    let mut server = Server::start(&java, &jar, &dir, 0, "level-type=minecraft\\:flat\n")?;
    let answers = record(&mut server, &cases);
    server.stop()?;
    let out = tests.join("recording.json");
    fs::write(&out, serde_json::to_string_pretty(&answers?)? + "\n")?;
    eprintln!("wrote {}", out.display());
    Ok(())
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
