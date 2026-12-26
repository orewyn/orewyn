//! `cargo xtask query-record`: send the datagrams of `crates/orewyn/tests/query/cases.json` to
//! the Query listener of the vanilla server and commit what it answers
//! ([ADR-0254](../../docs/adr/ADR-0254-the-query-listener.md)).

use std::fmt::Write as _;
use std::net::UdpSocket;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::vanilla::Recorder;

const TESTS: &str = "crates/orewyn/tests/query";
/// The Query port of the reference server.
const PORT: u16 = 25_599;
/// The handshake of the session ID that the cases use.
const HANDSHAKE: [u8; 7] = [0xfe, 0xfd, 9, 1, 2, 3, 4];

pub fn run(args: &[String]) -> Result<()> {
    let extra = format!("level-type=minecraft\\:flat\nenable-query=true\nquery.port={PORT}\n");
    let recorder = Recorder::start(args, "query", TESTS, &extra)?;
    let version = recorder.version.clone();
    let answers = record(&recorder.cases);
    recorder.finish(answers.map(|answers| json!({ "version": version, "answers": answers })))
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
