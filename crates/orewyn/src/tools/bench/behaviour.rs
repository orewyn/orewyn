//! Behaviours: scripts of steps on a simulated player's clock.
//!
//! The clock counts ticks of 50 ms from the start of the run.
//! `ponytail:` the steps are a fixed list, not a scripting language. Add a
//! step when a milestone needs one (block breaking in 0.2.1, chat in 0.2.4).

use serde::{Deserialize, Serialize};

use crate::tools::bench::error::BenchError;

/// The format version of behaviour files.
pub const FORMAT: u32 = 1;

/// One step of a behaviour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Step {
    /// Connect, log in offline, configure and join; answer keep-alives from then on.
    Join {
        /// The tick of the cycle.
        at: u32,
    },
    /// Send nothing more and close the connection.
    Leave {
        /// The tick of the cycle.
        at: u32,
    },
    /// A status request and ping on a new connection.
    Ping {
        /// The tick of the cycle.
        at: u32,
    },
    /// Do nothing for `ticks`.
    Wait {
        /// The tick of the cycle.
        at: u32,
        /// How long.
        ticks: u32,
    },
    /// Send a named serverbound packet with seeded field values.
    Send {
        /// The tick of the cycle.
        at: u32,
        /// One of [`crate::tools::testclient::SEND_NAMES`].
        packet: String,
        /// Send again every this many ticks.
        every: Option<u32>,
        /// Last tick of the cycle to send on.
        until: Option<u32>,
        /// Packets at each send. A group may override it.
        burst: Option<u32>,
    },
    /// A seeded random walk: one position packet at each of the ticks.
    Move {
        /// The tick of the cycle.
        at: u32,
        /// Move again every this many ticks (default 1).
        every: Option<u32>,
        /// Last tick of the cycle to move on.
        until: Option<u32>,
        /// Blocks between the homes of neighbouring players. The player at
        /// index `i` walks around `x = i * spread`; 0 (the default) keeps
        /// every player near the origin. With 600 or more, each player is
        /// in a region of its own.
        spread: Option<u32>,
        /// Fly along x instead of walking at random: each move goes this many blocks further
        /// from the start. The player at index `i` flies the lane at `z = i * spread`, so
        /// players with a `spread` of 64 or more never share a chunk.
        fly: Option<u32>,
        /// Walk on the floor at `y = 64` at walking pace instead: each player heads away from
        /// the spawn point at `0.5 64 0.5` in its own direction, and turns back after 100
        /// moves. A world with physics takes every one of these moves.
        stroll: Option<bool>,
    },
    /// Start the steps again, `at` ticks after this cycle began.
    Repeat {
        /// The tick of the cycle; at least 1.
        at: u32,
    },
}

/// A named script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Behaviour {
    /// The file format version.
    pub format: u32,
    /// The name scenarios use.
    pub id: String,
    /// The steps.
    pub steps: Vec<Step>,
}

impl Behaviour {
    /// Parses and checks a behaviour file.
    ///
    /// # Errors
    ///
    /// Fails if the text is not a behaviour of this format.
    pub fn parse(text: &str) -> Result<Self, BenchError> {
        let b: Self =
            toml::from_str(text).map_err(|e| BenchError::Format(format!("behaviour: {e}")))?;
        b.check()?;
        Ok(b)
    }

    fn check(&self) -> Result<(), BenchError> {
        let bad = |why: String| Err(BenchError::Format(format!("behaviour {}: {why}", self.id)));
        if self.format != FORMAT {
            return bad(format!("format must be {FORMAT}"));
        }
        for s in &self.steps {
            match s {
                Step::Repeat { at: 0 } => return bad("`repeat` at 0 never ends".into()),
                Step::Send { packet, .. }
                    if !crate::tools::testclient::SEND_NAMES.contains(&packet.as_str()) =>
                {
                    return bad(format!("unknown packet {packet:?}"));
                }
                Step::Send { every: Some(0), .. } | Step::Move { every: Some(0), .. } => {
                    return bad("`every` must be at least 1".into());
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHURN: &str = r#"
format = 1
id = "churn"
steps = [
  { at = 0,  do = "join" },
  { at = 20, do = "leave" },
  { at = 21, do = "repeat" },
]
"#;

    #[test]
    fn parses_the_steps() {
        let b = Behaviour::parse(CHURN).unwrap();
        assert_eq!(b.steps.len(), 3);
        assert_eq!(b.steps[2], Step::Repeat { at: 21 });
    }

    #[test]
    fn refuses_a_loop_that_never_advances() {
        let text = CHURN.replace("{ at = 21,", "{ at = 0,");
        assert!(Behaviour::parse(&text).is_err());
    }

    #[test]
    fn refuses_unknown_packets_and_fields() {
        let packet =
            "format = 1\nid = \"x\"\nsteps = [{ at = 0, do = \"send\", packet = \"nope\" }]";
        assert!(Behaviour::parse(packet).is_err());
        let field = "format = 1\nid = \"x\"\nsteps = [{ at = 0, do = \"join\", extra = 1 }]";
        assert!(Behaviour::parse(field).is_err());
    }

    #[test]
    fn round_trips_through_the_parser() {
        let b = Behaviour::parse(CHURN).unwrap();
        let again = Behaviour::parse(&toml::to_string(&b).unwrap()).unwrap();
        assert_eq!(b, again);
    }
}
