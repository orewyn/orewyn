#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use proptest::prelude::*;

use super::*;

fn stat() -> Stat {
    Stat {
        motd: "a\0motd".to_owned(),
        version: "1".to_owned(),
        map: "world".to_owned(),
        online: 1,
        max: 20,
        port: 25565,
        ip: "127.0.0.1".to_owned(),
    }
}

#[test]
fn a_short_or_foreign_datagram_is_not_a_request() {
    for datagram in [
        &b""[..],
        b"\xfe\xfd\x09\x01\x02\x03",
        b"\xfe\xfe\x09\x01\x02\x03\x04",
        b"\xfe\xfd\x05\x01\x02\x03\x04",
        b"\xfe\xfd\x00\x01\x02\x03\x04\0\0\0",
    ] {
        assert_eq!(parse(datagram), None, "{datagram:?}");
    }
}

#[test]
fn a_token_is_good_for_one_address_and_at_most_30_seconds() {
    let tokens = Tokens::new().unwrap();
    let asker: SocketAddr = "192.0.2.1:4000".parse().unwrap();
    let token = tokens.issue(asker, 100);
    assert!(tokens.accepts(asker, 100, token));
    assert!(tokens.accepts(asker, 100 + TOKEN_STEPS - 1, token));
    assert!(!tokens.accepts(asker, 100 + TOKEN_STEPS, token));
    assert!(!tokens.accepts("192.0.2.1:4001".parse().unwrap(), 100, token));
    assert!(!tokens.accepts("192.0.2.2:4000".parse().unwrap(), 100, token));
    assert_eq!(TOKEN_STEPS * TOKEN_STEP_SECS, 30);
}

#[test]
fn an_answer_fits_in_one_datagram_and_a_nul_ends_no_string_early() {
    let names = vec!["x".repeat(16); 10_000];
    let body = full_body(&stat(), &names);
    assert!(body.len() <= MAX_ANSWER);
    assert!(body.ends_with(b"\0\0"));
    assert!(basic_body(&stat()).starts_with(b"amotd\0SMP\0world\x001\x0020\0\xdd\x63127.0.0.1\0"));
}

proptest! {
    #[test]
    fn reading_never_panics(datagram in proptest::collection::vec(any::<u8>(), 0..64)) {
        let _ = parse(&datagram);
    }
}
