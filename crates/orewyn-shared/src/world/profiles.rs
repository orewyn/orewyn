//! The answer of `host:profiles`, as it travels from the host to a plugin.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// A player's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The UUID, with hyphens.
    pub id: String,
    /// The name as the profile writes it.
    pub name: String,
    /// The `textures` property as its value and signature. `None` is for a player without one.
    pub skin: Option<(String, String)>,
}

/// What a lookup found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The player.
    Found(Found),
    /// No player has the name or the UUID.
    Unknown,
    /// The profile service did not answer.
    Unavailable,
}

/// The bytes of an answer. They are a tag (0 found, 1 unknown, 2 unavailable), then for a found
/// player the UUID, name, skin value and signature, one a line. None of them holds a line break.
#[must_use]
pub fn encode(answer: &Answer) -> Vec<u8> {
    match answer {
        Answer::Found(f) => {
            let (value, signature) = f.skin.as_ref().map_or(("", ""), |(v, s)| (v, s));
            let mut out = Vec::from([0]);
            out.extend_from_slice([&f.id, &f.name, value, signature].join("\n").as_bytes());
            out
        }
        Answer::Unknown => Vec::from([1]),
        Answer::Unavailable => Vec::from([2]),
    }
}

/// The answer that `bytes` hold. `None` is when they are not one.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Answer> {
    match bytes.split_first()? {
        (0, rest) => {
            let mut lines = core::str::from_utf8(rest).ok()?.split('\n');
            let (id, name) = (lines.next()?.to_string(), lines.next()?.to_string());
            let (value, signature) = (lines.next()?, lines.next()?);
            let skin = (!value.is_empty()).then(|| (value.to_string(), signature.to_string()));
            Some(Answer::Found(Found { id, name, skin }))
        }
        (1, []) => Some(Answer::Unknown),
        (2, []) => Some(Answer::Unavailable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_reads_back() {
        let found = |skin| {
            Answer::Found(Found {
                id: "id".into(),
                name: "Ann".into(),
                skin,
            })
        };
        for answer in [
            found(Some(("v".into(), "s".into()))),
            found(None),
            Answer::Unknown,
            Answer::Unavailable,
        ] {
            assert_eq!(decode(&encode(&answer)), Some(answer));
        }
        assert_eq!(decode(b""), None);
        assert_eq!(decode(&[0, b'x']), None);
    }
}
