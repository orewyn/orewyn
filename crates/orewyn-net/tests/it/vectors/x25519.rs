//! The X25519 part of the login key exchange against Wycheproof. A peer's key
//! that gives an all-zero shared secret is refused, and so is a key that is not
//! in X.509 form.

use orewyn_net::auth::exchange::{Common, ExchangeError, KeyPair, PeerInfo, Side, spki};
use serde_json::Value;
use x25519_dalek::{PublicKey, StaticSecret};

use super::{bytes, cases, groups};

/// What Orewyn's exchange says to the peer's key `public`, in X.509 form.
fn agree(secret: [u8; 32], public: Vec<u8>) -> Result<(), ExchangeError> {
    let common = Common {
        protocol: 0,
        salt: 0,
        authenticate: true,
    };
    let peer = PeerInfo {
        name: "peer".into(),
        key: public,
    };
    KeyPair::from_secret(secret)
        .agree(Side::Server, "server", &peer, common)
        .map(|_| ())
}

/// The shared secret of the case, and the exchange's answer to its key.
fn check(case: &Value, secret: [u8; 32], public: [u8; 32], sent: Vec<u8>) {
    let shared = StaticSecret::from(secret).diffie_hellman(&PublicKey::from(public));
    let expected = bytes(case, "shared");
    assert_eq!(shared.as_bytes().as_slice(), expected, "{}", case["tcId"]);
    let answer = agree(secret, sent);
    if expected.iter().all(|&b| b == 0) {
        assert!(
            matches!(answer, Err(ExchangeError::WeakKey)),
            "{}: {answer:?}",
            case["tcId"]
        );
    } else {
        assert!(answer.is_ok(), "{}: {answer:?}", case["tcId"]);
    }
}

#[test]
fn raw_keys_match_wycheproof() {
    for group in groups("x25519_test.json") {
        for case in cases(&group) {
            assert_ne!(case["result"], "invalid", "{}", case["tcId"]);
            let secret = bytes(case, "private").try_into().unwrap();
            let public: [u8; 32] = bytes(case, "public").try_into().unwrap();
            check(case, secret, public, spki::encode(&public));
        }
    }
}

#[test]
fn keys_in_x509_form_match_wycheproof() {
    for group in groups("x25519_asn_test.json") {
        for case in cases(&group) {
            // Skipped: cases that are about a malformed private key. Orewyn
            // reads none: each login makes its own.
            if case["flags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|f| f == "MissingOctetString")
            {
                continue;
            }
            // The private key is PKCS #8, which ends with the raw key.
            let private = bytes(case, "private");
            let secret: [u8; 32] = private[private.len() - 32..].try_into().unwrap();
            let sent = bytes(case, "public");
            match spki::decode(&sent) {
                Some(public) if case["result"] != "invalid" => check(case, secret, public, sent),
                // Only a `valid` key has to be read: Java sends one form.
                _ => {
                    assert_ne!(case["result"], "valid", "{}", case["tcId"]);
                    let answer = agree(secret, sent);
                    assert!(
                        matches!(answer, Err(ExchangeError::BadKey)),
                        "{}: {answer:?}",
                        case["tcId"]
                    );
                }
            }
        }
    }
}
