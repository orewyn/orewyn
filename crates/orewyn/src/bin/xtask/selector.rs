//! `cargo xtask selector-record`: join the players of `crates/orewyn/tests/selectors/cases.json`
//! to the vanilla server, run each case over RCON and commit vanilla's answers.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

const TESTS: &str = "crates/orewyn/tests/selectors";
const PORT: u16 = 25_599;
const RCON_PORT: u16 = 25_597;
const PASSWORD: &str = "orewyn";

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
    let dir = cache.join(format!("selector-{version}"));
    // A fresh world: nothing of an earlier run is left.
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    let jar = cache.join(format!("server-{version}.jar"));
    // A later line wins in `server.properties`, so this port replaces the reference one.
    let extra = format!(
        "level-type=minecraft\\:flat\ndifficulty=peaceful\nwhite-list=false\nenforce-whitelist=false\nserver-port={PORT}\n\
         enable-rcon=true\nrcon.port={RCON_PORT}\nrcon.password={PASSWORD}\n"
    );
    let mut server = Server::start(&java, &jar, &dir, 0, &extra)?;
    let mut players = players(&root, &cases)?;
    std::thread::sleep(Duration::from_secs(12));
    let answers = match players.try_wait()? {
        Some(status) => bail!("the player client stopped early: {status}"),
        None => record(&cases),
    };
    players.kill()?;
    players.wait()?;
    server.stop()?;
    let out = tests.join("recording.json");
    let recording = json!({ "version": version, "answers": answers? });
    fs::write(&out, serde_json::to_string_pretty(&recording)? + "\n")?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

/// Builds the program that holds the players, and starts it.
fn players(root: &std::path::Path, cases: &Value) -> Result<Child> {
    let example = ["-p", "orewyn", "--features", "testclient", "--example"];
    let built = Command::new(env!("CARGO"))
        .current_dir(root)
        .arg("build")
        .args(example)
        .arg("selector_players")
        .status()?;
    ensure!(built.success(), "the player client did not build");
    let names = cases["players"].as_array().context("no `players`")?;
    Command::new(root.join("target/debug/examples/selector_players"))
        .arg(format!("127.0.0.1:{PORT}"))
        .args(names.iter().filter_map(Value::as_str))
        .spawn()
        .context("could not start the player client")
}

fn lines<'a>(cases: &'a Value, key: &str) -> Result<Vec<&'a str>> {
    let list = cases[key]
        .as_array()
        .with_context(|| format!("no `{key}`"))?;
    Ok(list.iter().filter_map(Value::as_str).collect())
}

/// Sets the scene and returns what vanilla answers to each case.
fn record(cases: &Value) -> Result<Vec<String>> {
    let mut rcon = Rcon::login()?;
    for key in ["vanilla_setup", "setup"] {
        for line in lines(cases, key)? {
            eprintln!("{line}: {}", rcon.run(line)?);
            // Chunks around a moved player load, and items come to rest.
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    std::thread::sleep(Duration::from_secs(5));
    lines(cases, "cases")?
        .into_iter()
        .map(|line| rcon.run(line))
        .collect()
}

/// A connection to the server's RCON port.
struct Rcon(TcpStream);

impl Rcon {
    fn login() -> Result<Self> {
        let mut rcon = Self(TcpStream::connect(("127.0.0.1", RCON_PORT))?);
        rcon.exchange(3, PASSWORD)?;
        Ok(rcon)
    }

    fn run(&mut self, line: &str) -> Result<String> {
        self.exchange(2, line)
    }

    fn exchange(&mut self, kind: i32, text: &str) -> Result<String> {
        let mut out = Vec::new();
        let length = i32::try_from(text.len() + 10)?;
        for n in [length, 1, kind] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(&[0, 0]);
        self.0.write_all(&out)?;
        let mut head = [0; 4];
        self.0.read_exact(&mut head)?;
        let mut body = vec![0; usize::try_from(i32::from_le_bytes(head))?];
        self.0.read_exact(&mut body)?;
        let text = body
            .get(8..body.len().saturating_sub(2))
            .unwrap_or_default();
        Ok(String::from_utf8_lossy(text).into_owned())
    }
}
