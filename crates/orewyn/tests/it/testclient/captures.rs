//! Every packet recorded from the vanilla server decodes, and encodes again
//! to the same bytes. Record with `cargo xtask capture`; without a capture
//! the test has nothing to check and says so.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::PathBuf;

use orewyn::tools::testclient::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::protocol::{BitSet, State, VERSION_NAME, read_varint};
use orewyn::tools::testclient::{Captured, read_capture};

fn check(frame: &Captured) -> Result<&'static str, String> {
    orewyn::tools::testclient::check_frame(frame.state, &frame.payload)
}

#[test]
fn every_captured_packet_decodes_and_encodes_the_same() {
    let dir = captures();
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

fn captures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla")
        .join(VERSION_NAME)
        .join("captures")
}

/// The highest sky light layer that a chunk packet names in its mask or its empty mask.
fn highest_sky_layer(frame: &Captured) -> Option<usize> {
    let mut body = frame.payload.as_slice();
    let id = read_varint(&mut body).ok()?;
    let Ok(Clientbound::LevelChunkWithLight(p)) = Clientbound::decode(id, body) else {
        return None;
    };
    let bit = |m: &BitSet, i: usize| m.bytes().get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
    let (mask, empty) = (&p.light.sky_y_mask, &p.light.empty_sky_y_mask);
    (0..64).rposition(|i| bit(mask, i) || bit(empty, i))
}

/// The vanilla server sends no sky light for the open sky above the terrain, which is why
/// orewyn leaves it out too: a client takes what is above the highest layer it got as lit.
/// The overworld has 24 chunk sections and so 26 layers of light, the last one layer 25.
#[test]
fn the_vanilla_server_leaves_out_the_sky_light_above_the_terrain() {
    let Ok(entries) = std::fs::read_dir(captures()) else {
        eprintln!("note: no captures; run `cargo xtask capture`");
        return;
    };
    let frames = entries.flat_map(|e| read_capture(&e.unwrap().path()).unwrap());
    let tops: Vec<usize> = frames
        .filter(|f| f.state == State::Play)
        .filter_map(|f| highest_sky_layer(&f))
        .collect();
    assert!(!tops.is_empty(), "the capture has no chunk with sky light");
    assert!(tops.iter().all(|top| *top < 25), "{tops:?}");
}
