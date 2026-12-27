//! The kinds of instance that a plugin runs in.

use serde::Deserialize;

/// Where a plugin runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// In a game instance.
    Game,
    /// In a proxy instance.
    Proxy,
    /// In the service instance, as the provider of cluster-scope contracts.
    Service,
}

impl Role {
    /// The name in manifests.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Proxy => "proxy",
            Self::Service => "service",
        }
    }
}
