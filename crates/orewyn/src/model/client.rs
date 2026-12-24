//! What a plugin can read and change about a player's client: the game mode
//! and the abilities ([ADR 0111](../../docs/adr/0111-host-clients-and-the-setback-rule.md)).
//!
//! Host contracts carry no records or floats yet, so both cross a contract
//! as `key=value` lines. `ponytail:` text instead of records. Upgrade path:
//! record and float values in `orewyn-contracts`, then a record in the WIT.

use std::fmt::Write as _;

/// A game mode, by its vanilla name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameMode {
    /// `survival`.
    Survival,
    /// `creative`.
    Creative,
    /// `adventure`.
    Adventure,
    /// `spectator`: what every player joins as
    /// ([ADR 0020](../../docs/adr/0020-join-as-spectator-in-the-void.md)).
    #[default]
    Spectator,
}

impl GameMode {
    /// The vanilla name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }

    /// The game mode with this vanilla name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Survival,
            Self::Creative,
            Self::Adventure,
            Self::Spectator,
        ]
        .into_iter()
        .find(|m| m.name() == name)
    }
}

/// The ability flags and speeds that the client gets in its abilities packet.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four ability flags of the protocol"
)]
pub struct Abilities {
    /// Takes no damage.
    pub invulnerable: bool,
    /// Flies now.
    pub flying: bool,
    /// May start flying.
    pub may_fly: bool,
    /// Breaks blocks at once and places without using items.
    pub instabuild: bool,
    /// The flying speed; vanilla 0.05.
    pub fly_speed: f32,
    /// The walking speed; vanilla 0.1.
    pub walk_speed: f32,
}

impl Default for Abilities {
    /// The abilities of a spectator.
    fn default() -> Self {
        Self::of(GameMode::Spectator)
    }
}

impl Abilities {
    /// The abilities that vanilla gives a game mode.
    #[must_use]
    pub const fn of(mode: GameMode) -> Self {
        let (creative, spectator) = (
            matches!(mode, GameMode::Creative),
            matches!(mode, GameMode::Spectator),
        );
        Self {
            invulnerable: creative || spectator,
            flying: spectator,
            may_fly: creative || spectator,
            instabuild: creative,
            fly_speed: 0.05,
            walk_speed: 0.1,
        }
    }

    /// The abilities as `key=value` lines.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (k, v) in [
            ("invulnerable", self.invulnerable),
            ("flying", self.flying),
            ("may-fly", self.may_fly),
            ("instabuild", self.instabuild),
        ] {
            let _ = writeln!(out, "{k}={v}");
        }
        let _ = writeln!(out, "fly-speed={}", self.fly_speed);
        let _ = write!(out, "walk-speed={}", self.walk_speed);
        out
    }

    /// Reads `key=value` lines. A key that is left out keeps its value in `base`.
    ///
    /// # Errors
    ///
    /// An unknown key, or a value that does not parse.
    pub fn from_text(text: &str, base: Self) -> Result<Self, String> {
        let mut a = base;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let (k, v) = line
                .split_once('=')
                .ok_or_else(|| format!("`{line}` is not `key=value`"))?;
            let flag = || {
                v.parse::<bool>()
                    .map_err(|_| format!("{k}: `{v}` is not true or false"))
            };
            let speed = || {
                v.parse::<f32>()
                    .ok()
                    .filter(|s| s.is_finite())
                    .ok_or_else(|| format!("{k}: `{v}` is not a number"))
            };
            match k {
                "invulnerable" => a.invulnerable = flag()?,
                "flying" => a.flying = flag()?,
                "may-fly" => a.may_fly = flag()?,
                "instabuild" => a.instabuild = flag()?,
                "fly-speed" => a.fly_speed = speed()?,
                "walk-speed" => a.walk_speed = speed()?,
                other => return Err(format!("no ability `{other}`")),
            }
        }
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abilities_round_trip_as_text_and_keep_what_is_left_out() {
        let a = Abilities::of(GameMode::Creative);
        assert_eq!(
            Abilities::from_text(&a.to_text(), Abilities::default()),
            Ok(a)
        );
        let fast = Abilities::from_text("fly-speed=0.2", a).map(|x| x.fly_speed);
        assert_eq!(fast, Ok(0.2));
        assert!(Abilities::from_text("wings=true", a).is_err());
    }

    #[test]
    fn game_modes_parse_by_their_vanilla_names() {
        assert_eq!(GameMode::parse("creative"), Some(GameMode::Creative));
        assert_eq!(GameMode::parse("god"), None);
        assert_ne!(
            Abilities::of(GameMode::Survival),
            Abilities::of(GameMode::Creative)
        );
    }
}
