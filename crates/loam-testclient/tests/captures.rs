//! Every packet recorded from the vanilla server decodes, and encodes again
//! to the same bytes. Record with `cargo xtask capture`; without a capture
//! the test has nothing to check and says so.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::PathBuf;

use loam_testclient::protocol::VERSION_NAME;
use loam_testclient::{Captured, read_capture};

fn check(frame: &Captured) -> Result<&'static str, String> {
    loam_testclient::check_frame(frame.state, &frame.payload)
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
