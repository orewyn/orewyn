//! The key exchange matches vanilla. The vectors come from running
//! vanilla 26.4.1's `SessionKeyExchange` with fixed key pairs.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::net::auth::exchange::{Common, ExchangeError, KeyPair, PeerInfo, SERVER_NAME, Side};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn fill(start: u8) -> [u8; 32] {
    std::array::from_fn(|i| start + u8::try_from(i).unwrap())
}

const COMMON: Common = Common {
    protocol: 779,
    salt: 0x0123_4567_89ab_cdef,
    authenticate: true,
};
const SERVER_PUB: &str =
    "302a300506032b656e03210007a37cbc142093c8b755dc1b10e86cb426374ad16aa853ed0bdfc0b2b86d1c7c";
const CLIENT_PUB: &str =
    "302a300506032b656e0321007d9c24316539825c1896e57f28197746793ce60cbee3ad47da9d07b85fa55e2a";

#[test]
fn public_keys_match_java() {
    assert_eq!(KeyPair::from_secret(fill(1)).public_spki(), hex(SERVER_PUB));
    assert_eq!(
        KeyPair::from_secret(fill(100)).public_spki(),
        hex(CLIENT_PUB)
    );
}

#[test]
fn both_sides_derive_vanillas_keys_and_digests() {
    let client_info = PeerInfo {
        name: "Steve".into(),
        key: hex(CLIENT_PUB),
    };
    let server_info = PeerInfo {
        name: SERVER_NAME.into(),
        key: hex(SERVER_PUB),
    };
    let server = KeyPair::from_secret(fill(1))
        .agree(Side::Server, SERVER_NAME, &client_info, COMMON)
        .unwrap();
    let client = KeyPair::from_secret(fill(100))
        .agree(Side::Client, "Steve", &server_info, COMMON)
        .unwrap();
    let digest: [u8; 32] = hex("28a8d02bb5d4a04db7d357c7d5bdc2be6f1457e902969a2b58c7a3a96de1d129")
        .try_into()
        .unwrap();
    assert_eq!(server.integrity_digest(), digest);
    assert_eq!(client.integrity_digest(), digest);
    server.verify_integrity(&digest).unwrap();
    assert_eq!(
        server.server_id(),
        "L3R4JIBSUE3M8ON2BL3MD2KA9ACCBA4CSMT0G42L"
    );
    assert_eq!(client.server_id(), server.server_id());

    let (out, inb) = server.stream_keys(Side::Server);
    assert_eq!(out.key.to_vec(), hex("37236632ccdbfdfbc8cae75788d2c587"));
    assert_eq!(out.iv.to_vec(), hex("f384be6a60df054d886cc38b281b0f40"));
    assert_eq!(inb.key.to_vec(), hex("2866c2699a2a8de380c90c579d8e7bc5"));
    assert_eq!(inb.iv.to_vec(), hex("3d7b90e2315a29270673e36d3dbe8366"));
    let (c_out, c_in) = client.stream_keys(Side::Client);
    assert_eq!((c_out, c_in), (inb, out));
}

#[test]
fn a_wrong_digest_is_refused() {
    let client_info = PeerInfo {
        name: "Steve".into(),
        key: hex(CLIENT_PUB),
    };
    let server = KeyPair::from_secret(fill(1))
        .agree(Side::Server, SERVER_NAME, &client_info, COMMON)
        .unwrap();
    assert!(matches!(
        server.verify_integrity(&[0; 32]),
        Err(ExchangeError::BadDigest)
    ));
}

#[test]
fn bad_and_weak_keys_are_refused() {
    let mut short = PeerInfo {
        name: "Steve".into(),
        key: hex(CLIENT_PUB),
    };
    short.key.pop();
    assert!(matches!(
        KeyPair::from_secret(fill(1)).agree(Side::Server, SERVER_NAME, &short, COMMON),
        Err(ExchangeError::BadKey)
    ));
    // The all-zero point has small order.
    let mut zero = hex(CLIENT_PUB);
    zero[12..].fill(0);
    let weak = PeerInfo {
        name: "Steve".into(),
        key: zero,
    };
    assert!(matches!(
        KeyPair::from_secret(fill(1)).agree(Side::Server, SERVER_NAME, &weak, COMMON),
        Err(ExchangeError::WeakKey)
    ));
}

#[test]
fn offline_uuid_matches_vanilla() {
    // UUID.nameUUIDFromBytes("OfflinePlayer:Notch".getBytes(UTF_8))
    assert_eq!(
        orewyn::net::auth::offline_uuid("Notch").to_string(),
        "b50ad385-829d-3141-a216-7e7d7539ba7f"
    );
}
