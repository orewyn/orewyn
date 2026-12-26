use proptest::prelude::*;

use super::*;

proptest! {
    #[test]
    fn any_answer_is_read_or_refused(
        bytes in proptest::collection::vec(any::<u8>(), 0..256),
        version in prop::sample::select(vec![DEFAULT_VERSION, LAZY_SESSION]),
    ) {
        let Some(secret) = ForwardingSecret::new("a test secret") else {
            return Err(TestCaseError::fail("the secret is long enough"));
        };
        let _ = read(&secret, &bytes);
        // Signed, so that the fields behind the signature are reached.
        let _ = read(&secret, &sign(&secret, &bytes));
        let _ = read(&secret, &sign(&secret, &[&[version][..], &bytes].concat()));
        let address = [&[version, 9][..], b"127.0.0.1", &bytes].concat();
        let _ = read(&secret, &sign(&secret, &address));
    }
}
