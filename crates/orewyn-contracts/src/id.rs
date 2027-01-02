//! Plugin IDs: `namespace:name`, where the name can nest with `/`.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use crate::plugin::error::ManifestError;

/// A plugin ID such as `acme:arena/lobby`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginId(Arc<str>);

impl PluginId {
    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The ID one level up (`a:b` for `a:b/c`), or `None` at the top.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        self.0.rsplit_once('/').map(|(p, _)| Self(p.into()))
    }

    /// Whether `other` is this ID or below it.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        other.0 == self.0
            || other
                .0
                .strip_prefix(&*self.0)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl fmt::Display for PluginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn segment_ok(s: &str, first_alpha: bool) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let first_ok = if first_alpha {
        first.is_ascii_lowercase()
    } else {
        first.is_ascii_lowercase() || first.is_ascii_digit()
    };
    first_ok && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

impl FromStr for PluginId {
    type Err = ManifestError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || ManifestError::BadId(s.to_owned());
        let (namespace, name) = s.split_once(':').ok_or_else(bad)?;
        if !segment_ok(namespace, true) || name.is_empty() {
            return Err(bad());
        }
        if !name.split('/').all(|seg| segment_ok(seg, false)) {
            return Err(bad());
        }
        Ok(Self(s.into()))
    }
}
