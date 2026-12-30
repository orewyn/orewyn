//! The HMAC-SHA256 of Velocity forwarding against Wycheproof
//! (docs/design/testing.md#published-test-vectors).
//!
//! Skipped: keys under `ForwardingSecret::MIN_LEN` bytes, which no secret
//! takes, and groups with truncated tags, which a payload cannot hold: its
//! signature is 32 bytes.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails by panicking"
)]

use std::path::Path;

use orewyn_edge::forwarding::{ForwardingError, ForwardingSecret, read, sign};
use serde_json::Value;

fn bytes(case: &Value, field: &str) -> Vec<u8> {
    let text = case[field].as_str().unwrap();
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn signatures_match_wycheproof() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vectors/wycheproof/testvectors_v1/hmac_sha256_test.json");
    let text = std::fs::read(path).expect("run .github/scripts/test-vectors.sh");
    let json: Value = serde_json::from_slice(&text).unwrap();
    let mut ran = 0;
    for group in json["testGroups"].as_array().unwrap() {
        if group["tagSize"] != 256 {
            continue;
        }
        for case in group["tests"].as_array().unwrap() {
            let Some(secret) = ForwardingSecret::new(bytes(case, "key")) else {
                continue;
            };
            let (message, tag) = (bytes(case, "msg"), bytes(case, "tag"));
            let valid = case["result"] == "valid";
            let signed = sign(&secret, &message);
            assert_eq!(signed[..32] == tag, valid, "{}", case["tcId"]);
            // A message is not a payload, so only the signature check counts.
            let answer = read(&secret, &[tag, message].concat());
            let refused = matches!(answer, Err(ForwardingError::Signature));
            assert_eq!(refused, !valid, "{}", case["tcId"]);
            ran += 1;
        }
    }
    assert!(ran > 50, "only {ran} cases ran");
}
