//! The readers of the answers of the services, on any text, for the fuzz target
//! and the property tests.

use super::keys::{PUBLIC_KEYS, certificate_keys};
use super::{Profile, VERIFY, body, lookup};

/// Reads `text` as each answer of the services: the discovery document, the
/// verify answer, a profile, a lookup by name and the public keys.
pub fn read_answers(text: &str) {
    if let Ok(doc) = body::document(text) {
        for pointer in [VERIFY, PUBLIC_KEYS] {
            let _ = body::endpoint_in("https://discovery.invalid", &doc, pointer);
        }
    }
    let _ = Profile::from_json("name", text);
    let _ = Profile::named_from_json(text);
    let _ = lookup::named(text);
    let _ = certificate_keys(text);
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::read_answers;

    proptest! {
        #[test]
        fn any_answer_is_read_or_refused(
            text in any::<String>(),
            id in "[0-9a-f-]{0,40}",
            url in "(https?://)?[^\"\\\\]{0,20}",
        ) {
            read_answers(&text);
            read_answers(&format!(
                r#"{{"id":"{id}","name":"{id}","properties":[{{"name":"{id}","value":"{id}"}}],"discovery":{{"session":{{"endpoints":{{"verify":{{"uri":"{url}"}}}}}}}}}}"#
            ));
        }
    }
}
