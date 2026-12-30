//! Published known-answer vectors of the cryptography of the login
//! (docs/design/testing.md#published-test-vectors). The vectors of the link
//! are in `link/limbo.rs`.

mod aes_cfb8;
mod hkdf_hmac;
mod rsa;
mod x25519;

use std::path::Path;

use serde_json::Value;

/// A file that `.github/scripts/test-vectors.sh` fetches into `data/vectors`.
pub(crate) fn fetched(path: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vectors")
        .join(path);
    std::fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}. Run .github/scripts/test-vectors.sh",
            path.display()
        )
    })
}

/// The test groups of a Wycheproof file.
fn groups(file: &str) -> Vec<Value> {
    let bytes = fetched(&format!("wycheproof/testvectors_v1/{file}"));
    let json: Value = serde_json::from_slice(&bytes).unwrap();
    json["testGroups"].as_array().unwrap().clone()
}

/// The cases of a group.
fn cases(group: &Value) -> &[Value] {
    group["tests"].as_array().unwrap()
}

/// The bytes of a hex field.
fn bytes(case: &Value, field: &str) -> Vec<u8> {
    hex(case[field].as_str().unwrap())
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
