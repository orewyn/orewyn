//! The world seed from config text, as vanilla reads it.

/// The seed of a text: an integer as it is, other text as Java's `String.hashCode`. It is `None`
/// for an empty text, which means a random seed.
#[must_use]
pub fn seed_from_text(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(n) = text.parse::<i64>() {
        return Some(n);
    }
    Some(i64::from(java_hash(text)))
}

/// Java's `String.hashCode`: `h = 31 * h + c` over UTF-16 code units, wrapping in 32 bits.
#[must_use]
pub fn java_hash(text: &str) -> i32 {
    text.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}
