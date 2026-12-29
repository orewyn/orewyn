//! The keys of the moods that only one type has: a bee, a cat, a creaking and a warden.

use super::{Form, Out, Row, boolean, byte, int};

/// The most anger of a warden, as vanilla counts it.
const MOST_ANGER: i32 = 150;

/// Where a mood of a kind goes, and what it takes.
pub(super) fn row(kind: &str, key: &str) -> Option<Row> {
    Some(match (kind, key) {
        ("bee", "stung") => byte(18, Form::Flag(0x04)),
        ("bee", "angry") => Row {
            index: 19,
            form: Form::Flag(1),
            out: Out::AngerEnd,
        },
        ("cat", "lying") => boolean(21),
        ("cat", "relaxed") => boolean(22),
        ("creaking", "active") => boolean(17),
        ("creaking", "crumbling") => boolean(18),
        ("warden", "anger") => int(16, Form::Int(0, MOST_ANGER)),
        _ => return None,
    })
}
