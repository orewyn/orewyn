use std::fmt;

use serde::{Deserialize, Serialize};

use crate::vanilla::progress::Error;

/// A namespaced identifier such as `minecraft:story/root`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Id(Box<str>);

impl Id {
    /// Parses an identifier; the namespace `minecraft` is added when missing.
    ///
    /// # Errors
    ///
    /// Fails on an empty part or a character that vanilla does not allow.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let (namespace, path) = text.split_once(':').unwrap_or(("minecraft", text));
        let ok = |s: &str, slash: bool| {
            !s.is_empty()
                && s.bytes().all(|b| {
                    b.is_ascii_lowercase()
                        || b.is_ascii_digit()
                        || matches!(b, b'_' | b'.' | b'-')
                        || (slash && b == b'/')
                })
        };
        if !ok(namespace, false) || !ok(path, true) {
            return Err(Error::invalid(text, "not an identifier"));
        }
        Ok(Self(format!("{namespace}:{path}").into()))
    }

    /// The whole identifier, with its namespace.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The part after the colon.
    #[must_use]
    pub fn path(&self) -> &str {
        self.0.split_once(':').map_or(&self.0, |(_, path)| path)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Id;

    #[test]
    fn parses_and_adds_the_namespace() {
        let id = Id::parse("story/root").map(|i| i.to_string());
        assert_eq!(id.ok().as_deref(), Some("minecraft:story/root"));
        assert!(Id::parse("A:b").is_err());
        assert!(Id::parse("a:").is_err());
    }
}
