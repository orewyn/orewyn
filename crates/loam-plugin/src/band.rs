//! Bands: the order in which plugins win a tie of one decision kind.

use std::fmt;
use std::str::FromStr;

use serde::Deserialize;

/// A band, from the highest to the lowest. The derived order puts `Admin`
/// first, so a sort by band lists the strongest decision first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Band {
    /// Rules of the admin. The only band that can Allow.
    Admin,
    /// Plugins that protect something: bans, regions, anti-cheat.
    Protection,
    /// Game logic. The default band.
    #[default]
    Gameplay,
    /// Looks only: MOTD, tab list.
    Cosmetic,
}

impl Band {
    /// The name in the manifest and the config.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Protection => "protection",
            Self::Gameplay => "gameplay",
            Self::Cosmetic => "cosmetic",
        }
    }
}

impl fmt::Display for Band {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Band {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "admin" => Ok(Self::Admin),
            "protection" => Ok(Self::Protection),
            "gameplay" => Ok(Self::Gameplay),
            "cosmetic" => Ok(Self::Cosmetic),
            other => Err(format!(
                "unknown band `{other}`; use admin, protection, gameplay or cosmetic"
            )),
        }
    }
}
