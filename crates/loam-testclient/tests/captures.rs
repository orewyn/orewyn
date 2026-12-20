//! Every packet recorded from the vanilla server decodes, and encodes again
//! to the same bytes. Record with `cargo xtask capture`; without a capture
//! the test has nothing to check and says so.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::PathBuf;

use loam_testclient::protocol::generated::{configuration, login, play, status};
use loam_testclient::protocol::{DecodeResult, State, VERSION_NAME, read_varint};
use loam_testclient::{Captured, read_capture};

/// Decodes a clientbound body and encodes it again.
fn re_encode(state: State, id: i32, body: &[u8]) -> DecodeResult<(Vec<u8>, &'static str)> {
    let mut out = Vec::new();
    let name = match state {
        State::Status => {
            let p = status::Clientbound::decode(id, body)?;
            p.encode_body(&mut out);
            p.name()
        }
        State::Login => {
            let p = login::Clientbound::decode(id, body)?;
            p.encode_body(&mut out);
            p.name()
        }
        State::Configuration => {
            let p = configuration::Clientbound::decode(id, body)?;
            p.encode_body(&mut out);
            p.name()
        }
        _ => {
            let p = play::Clientbound::decode(id, body)?;
            p.encode_body(&mut out);
            p.name()
        }
    };
    Ok((out, name))
}

fn check(frame: &Captured) -> Result<&'static str, String> {
    let mut body = frame.payload.as_slice();
    let id = read_varint(&mut body).map_err(|e| e.to_string())?;
    let (again, name) = re_encode(frame.state, id, body)
        .map_err(|e| format!("{:?} {id:#04x}: {e}", frame.state))?;
    if again == body {
        Ok(name)
    } else {
        Err(format!("{name} encodes to different bytes"))
    }
}

#[test]
fn every_captured_packet_decodes_and_encodes_the_same() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla")
        .join(VERSION_NAME)
        .join("captures");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!(
            "note: no captures in {}; run `cargo xtask capture`",
            dir.display()
        );
        return;
    };
    let mut failures = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    let mut count = 0;
    for path in entries.map(|e| e.unwrap().path()) {
        for frame in read_capture(&path).unwrap() {
            count += 1;
            match check(&frame) {
                Ok(name) => {
                    names.insert(name);
                }
                Err(e) => failures.push(e),
            }
        }
    }
    eprintln!("{count} captured packets, {} distinct", names.len());
    assert!(
        failures.is_empty(),
        "{} failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
