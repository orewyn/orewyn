//! `cargo xtask map-record`: build the blocks of `crates/orewyn/tests/maps/cases.json` in the
//! vanilla server, let a client hold a new map there and commit the colours vanilla draws
//! (ADR-0672).

use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use crate::reference::server::Server;
use crate::vanilla::Recorder;

const TESTS: &str = "crates/orewyn/tests/maps";
const PORT: u16 = 25_598;
/// How long the client holds the map: every column is drawn many times over.
const SECONDS: &str = "15";

/// A later line wins in `server.properties`, so this port replaces the reference one.
const PROPERTIES: &str = "level-type=minecraft\\:flat\nwhite-list=false\n\
                          enforce-whitelist=false\nview-distance=8\nsimulation-distance=8\n\
                          difficulty=peaceful\nserver-port=25598\n";

pub fn run(args: &[String]) -> Result<()> {
    let mut recorder = Recorder::start(args, "map", TESTS, PROPERTIES)?;
    let rows = record(&mut recorder);
    recorder.finish(rows)
}

fn build(server: &mut Server, cases: &Value) -> Result<()> {
    server.command("forceload add -64 -64 63 63")?;
    std::thread::sleep(Duration::from_secs(5));
    for line in cases["build"].as_array().context("no `build`")? {
        let line = line.as_str().context("a command that is no string")?;
        let reply = server.reply(line)?;
        ensure!(
            reply.iter().any(|l| l.contains("filled") || l.contains("Changed")),
            "{line}: {reply:?}"
        );
    }
    Ok(())
}

/// The rows of the map that vanilla draws, in hexadecimal.
fn record(recorder: &mut Recorder) -> Result<Vec<String>> {
    build(&mut recorder.server, &recorder.cases)?;
    let cargo = || {
        let mut cargo = Command::new(env!("CARGO"));
        cargo.current_dir(&recorder.root);
        cargo
    };
    let example = ["-p", "orewyn", "--features", "testclient", "--example", "hold_map"];
    let built = cargo().arg("build").args(example).status()?;
    ensure!(built.success(), "the client did not build");
    let out = recorder.root.join(".cache").join("map-picture.txt");
    let mut client = cargo()
        .args(["run", "--quiet"])
        .args(example)
        .arg("--")
        .arg(format!("127.0.0.1:{PORT}"))
        .arg(&out)
        .arg(SECONDS)
        .spawn()
        .context("could not run the map client")?;
    std::thread::sleep(Duration::from_secs(4));
    let [x, y, z] = [0, 1, 2].map(|i| recorder.cases["player"][i].clone());
    recorder.server.command(&format!("tp Capture {x} {y} {z}"))?;
    recorder.server.command("give Capture map")?;
    let status = client.wait().context("the map client did not finish")?;
    ensure!(status.success(), "the map client failed");
    let text = std::fs::read_to_string(&out)?;
    Ok(text.lines().map(str::to_owned).collect())
}
