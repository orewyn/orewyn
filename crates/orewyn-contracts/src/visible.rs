//! How a string that a plugin chose is shown in the reason that refuses it
//! ([security](../../../docs/design/security.md#plugins)).

/// `text` with every character but visible ASCII and the space escaped, so that it can
/// neither add a line to an error nor send an escape sequence to a terminal (CWE-117,
/// CWE-150). Visible text is unchanged, so to escape twice is to escape once.
#[must_use]
pub fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == ' ' || c.is_ascii_graphic() {
            out.push(c);
        } else {
            out.extend(c.escape_default());
        }
    }
    out
}

#[cfg(test)]
#[path = "visible/tests.rs"]
mod tests;
