//! HKDF-SHA256 and HMAC-SHA256 against Wycheproof, called as the login key
//! exchange calls them (`auth/exchange/derive.rs`). The HMAC of Velocity
//! forwarding is tested in `orewyn-edge`.
//!
//! Skipped: HMAC groups with truncated tags, because `derive.rs` compares whole
//! 32-byte tags.

use hkdf::Hkdf;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::Sha256;

use super::{bytes, cases, groups};

#[test]
fn key_derivation_matches_wycheproof() {
    for group in groups("hkdf_sha256_test.json") {
        for case in cases(&group) {
            let hk = Hkdf::<Sha256>::new(Some(&bytes(case, "salt")), &bytes(case, "ikm"));
            let size = usize::try_from(case["size"].as_u64().unwrap()).unwrap();
            let mut out = vec![0; size];
            let expanded = hk.expand(&bytes(case, "info"), &mut out);
            if case["result"] == "invalid" {
                assert!(expanded.is_err(), "{}", case["tcId"]);
            } else {
                assert!(expanded.is_ok(), "{}", case["tcId"]);
                assert_eq!(out, bytes(case, "okm"), "{}", case["tcId"]);
            }
        }
    }
}

#[test]
fn digest_checks_match_wycheproof() {
    for group in groups("hmac_sha256_test.json") {
        if group["tagSize"] != 256 {
            continue;
        }
        for case in cases(&group) {
            let mut mac = Hmac::<Sha256>::new_from_slice(&bytes(case, "key")).unwrap();
            mac.update(&bytes(case, "msg"));
            let taken = mac.verify_slice(&bytes(case, "tag")).is_ok();
            assert_eq!(taken, case["result"] == "valid", "{}", case["tcId"]);
        }
    }
}
