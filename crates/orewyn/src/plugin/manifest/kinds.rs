//! The kind of a plugin: foundation, extension, or both
//! ([ADR 0095](../../../../docs/adr/0095-the-plugin-kind-is-a-list.md)).

use serde::Deserialize;

use super::{Kind, Manifest};
use crate::plugin::error::ManifestError;

/// The contracts that the core defines and a foundation implements. Each is
/// marked `orewyn:contract engine` in its WIT; a test in `orewyn-host` checks that
/// this list and the marks agree.
pub const ENGINE_CONTRACTS: &[&str] = &[
    "orewyn:world-gen/api",
    "orewyn:lighting/api",
    "orewyn:world-upgrade/api",
    "orewyn:service-storage/api",
    "test:engine-motion/api",
    "test:engine-collision/api",
    "test:greeter/api",
];

/// What the manifest says: a string or a list.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum RawKinds {
    One(Kind),
    Many(Vec<Kind>),
}

/// The kinds of one plugin: not empty, no repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kinds(Vec<Kind>);

impl RawKinds {
    pub(super) fn checked(self, plugin: &str) -> Result<Kinds, ManifestError> {
        let list = match self {
            Self::One(k) => vec![k],
            Self::Many(l) => l,
        };
        let invalid = |reason: &str| ManifestError::Invalid {
            plugin: plugin.to_owned(),
            reason: reason.to_owned(),
        };
        if list.is_empty() {
            return Err(invalid(
                "`kind` is an empty list; use `foundation`, `extension` or both",
            ));
        }
        let mut seen = Vec::new();
        for k in &list {
            if seen.contains(k) {
                return Err(invalid(&format!(
                    "`kind` lists `{}` twice",
                    Kinds::name(*k)
                )));
            }
            seen.push(*k);
        }
        Ok(Kinds(list))
    }
}

impl Kinds {
    /// The kinds of a plugin that has only this one.
    #[must_use]
    pub fn only(kind: Kind) -> Self {
        Self(vec![kind])
    }

    /// Whether the plugin is a foundation (alone or with `extension`).
    #[must_use]
    pub fn is_foundation(&self) -> bool {
        self.0.contains(&Kind::Foundation)
    }

    /// Whether the plugin is an extension (alone or with `foundation`).
    #[must_use]
    pub fn is_extension(&self) -> bool {
        self.0.contains(&Kind::Extension)
    }

    /// The kinds, in the order of the manifest.
    #[must_use]
    pub fn as_slice(&self) -> &[Kind] {
        &self.0
    }

    fn name(kind: Kind) -> &'static str {
        match kind {
            Kind::Foundation => "foundation",
            Kind::Extension => "extension",
        }
    }
}

impl PartialEq<Kind> for Kinds {
    fn eq(&self, other: &Kind) -> bool {
        self.0.as_slice() == [*other]
    }
}

/// A foundation provides an engine contract, and only a foundation does.
pub(super) fn check(
    m: &Manifest,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    let engine: Vec<&str> = m
        .provides
        .keys()
        .map(String::as_str)
        .filter(|c| ENGINE_CONTRACTS.contains(c))
        .collect();
    if m.kind.is_foundation() && engine.is_empty() {
        let listed: Vec<&str> = m.provides.keys().map(String::as_str).collect();
        let not_engine = if listed.is_empty() {
            String::new()
        } else {
            format!("; not among them: {}", listed.join(", "))
        };
        return Err(invalid(format!(
            "the kind `foundation` needs an engine contract in [provides] ({}){not_engine}; \
             a plugin that provides none is an `extension`",
            ENGINE_CONTRACTS.join(", ")
        )));
    }
    if !m.kind.is_foundation() && !engine.is_empty() {
        return Err(invalid(format!(
            "{} is an engine contract; a plugin that provides it needs the kind \
             `foundation` (use `kind = [\"foundation\", \"extension\"]` to add game logic)",
            engine.join(", ")
        )));
    }
    Ok(())
}
