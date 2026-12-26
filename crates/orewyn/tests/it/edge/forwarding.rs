//! The forwarding payload: the layout a Velocity proxy sends, and what the reader refuses.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::edge::forwarding::{
    Forwarded, ForwardingError, ForwardingSecret, Profile, read, request, sign, write,
};
use orewyn::protocol::Uuid;

fn secret() -> ForwardingSecret {
    ForwardingSecret::new("a test secret").unwrap()
}

/// The fields after the signature, byte by byte: version 4, "`::1%lo`", UUID 1, "Al", no properties.
fn body() -> Vec<u8> {
    let mut b = vec![4, 6];
    b.extend_from_slice(b"::1%lo");
    b.extend_from_slice(&1u128.to_be_bytes());
    b.extend_from_slice(&[2, b'A', b'l', 0]);
    b
}

#[test]
fn a_payload_written_by_hand_reads_and_an_ipv6_zone_is_dropped() {
    let player = read(&secret(), &sign(&secret(), &body())).unwrap();
    let want = Forwarded {
        address: "::1".parse().unwrap(),
        profile: Profile {
            id: Uuid::from_u128(1),
            name: "Al".to_owned(),
            properties: Vec::new(),
        },
    };
    assert_eq!(player, want);
}

#[test]
fn the_version_follows_the_request() {
    let player = read(&secret(), &sign(&secret(), &body())).unwrap();
    // Byte 32 is the version, after the signature.
    for (requested, version) in [(request(), 4), (vec![1], 1), (vec![3], 1), (Vec::new(), 1)] {
        let answer = write(&secret(), &player, &requested);
        assert_eq!(answer[32], version, "{requested:?}");
        assert_eq!(read(&secret(), &answer).unwrap(), player);
    }
}

#[test]
fn signed_but_wrong_payloads_are_refused() {
    let signed = |b: &[u8]| read(&secret(), &sign(&secret(), b)).unwrap_err();
    let mut other_version = body();
    other_version[0] = 2;
    assert!(matches!(
        signed(&other_version),
        ForwardingError::Version(2)
    ));
    let mut longer = body();
    longer.push(0);
    assert!(matches!(signed(&longer), ForwardingError::Trailing(1)));
    let cut = &body()[..20];
    assert!(matches!(signed(cut), ForwardingError::Payload(_)));
    let mut not_an_address = body();
    not_an_address[2] = b'x';
    assert!(matches!(
        signed(&not_an_address),
        ForwardingError::Address(_)
    ));
    assert!(matches!(
        read(&secret(), &[0; 31]),
        Err(ForwardingError::Short(31))
    ));
}
