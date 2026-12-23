//! `cargo xtask query-record`: send the datagrams of `crates/orewyn/tests/query/cases.json` to
//! the Query listener of the vanilla server and commit what it answers
//! ([ADR 0700](../../docs/adr/0700-the-query-listener.md)).

use std::fmt::Write as _;
use std::fs;
use std::net::UdpSocket;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

const TESTS: &str = "crates/orewyn/tests/query";
/// The Query port of the reference server.
const PORT: u16 = 25_599;
/// The handshake of the session ID that the cases use.
const HANDSHAKE: [u8; 7] = [0xfe, 0xfd, 9, 1, 2, 3, 4];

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
    let dir = cache.join(format!("query-{version}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    let jar = cache.join(format!("server-{version}.jar"));
    let extra = format!("level-type=minecraft\\:flat\nenable-query=true\nquery.port={PORT}\n");
    let mut server = Server::start(&java, &jar, &dir, 0, &extra)?;
    let answers = record(&cases);
    server.stop()?;
    let out = tests.join("recording.json");
    let recording = json!({ "version": version, "answers": answers? });
    fs::write(&out, serde_json::to_string_pretty(&recording)? + "\n")?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

/// The answer of vanilla to each case, in hex; `null` for none.
fn record(cases: &Value) -> Result<Vec<Option<String>>> {
    let socket = UdpSocket::bind("127.0.0.1:0")?;
    socket.connect(("127.0.0.1", PORT))?;
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;
    let token = token(&socket)?;
    let cases = cases.as_array().context("the cases are not a list")?;
    cases
        .iter()
        .map(|case| {
            let send = case["send"].as_str().context("a case without `send`")?;
            let send = send
                .replace("{token}", &hex(&token.to_be_bytes()))
                .replace("{wrong}", &hex(&token.wrapping_add(1).to_be_bytes()));
            socket.send(&unhex(&send)?)?;
            Ok(receive(&socket).map(|answer| hex(&answer)))
        })
        .collect()
}

fn receive(socket: &UdpSocket) -> Option<Vec<u8>> {
    let mut buffer = vec![0; 65_535];
    let length = socket.recv(&mut buffer).ok()?;
    buffer.get(..length).map(<[u8]>::to_vec)
}

/// Asks for a token until the listener, which starts after the server is ready, answers.
fn token(socket: &UdpSocket) -> Result<i32> {
    for _ in 0..30 {
        socket.send(&HANDSHAKE)?;
        if let Some(answer) = receive(socket) {
            let digits = answer.get(5..answer.len().saturating_sub(1));
            let digits = std::str::from_utf8(digits.context("a short handshake answer")?)?;
            return Ok(digits.parse()?);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    bail!("the vanilla server did not answer the handshake")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn unhex(text: &str) -> Result<Vec<u8>> {
    ensure!(text.len().is_multiple_of(2), "odd hex: {text}");
    (0..text.len())
        .step_by(2)
        .map(|at| {
            let pair = text.get(at..at + 2).context("not ASCII")?;
            Ok(u8::from_str_radix(pair, 16)?)
        })
        .collect()
}
