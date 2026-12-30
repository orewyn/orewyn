//! The RSA signature check of chat against Wycheproof. The login key exchange
//! has no RSA since 26.4 (ADR-0017): what is left is the player's chat key.
//!
//! Skipped: the SHA-1 check of Mojang's signature on a chat key
//! (`session_key_is_signed`), because Wycheproof has no RSA PKCS #1 v1.5 SHA-1
//! signature vectors. Its input is signed by Mojang, not by the player.

use orewyn_net::auth::chat::rsa_sha256_signed;

use super::{bytes, cases, groups};

#[test]
fn signature_checks_match_wycheproof() {
    for size in [2048, 3072, 4096, 8192] {
        for group in groups(&format!("rsa_signature_{size}_sha256_test.json")) {
            // The X.509 form, which is what a player sends.
            let key = bytes(&group, "publicKeyDer");
            for case in cases(&group) {
                let taken = rsa_sha256_signed(&key, &bytes(case, "msg"), &bytes(case, "sig"));
                // `acceptable` may go either way.
                if case["result"] != "acceptable" {
                    let valid = case["result"] == "valid";
                    assert_eq!(taken, valid, "{size} bits, case {}", case["tcId"]);
                }
            }
        }
    }
}
