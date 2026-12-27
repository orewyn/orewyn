//! NBT written as text, as vanilla's commands take it and its block predicates save it.

mod read;
#[cfg(test)]
mod tests;
mod write;

pub(crate) use read::parse_prefix;
pub use read::{ParseError, parse};
pub use write::write;

/// Whether a character needs no quotes.
fn bare(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')
}
