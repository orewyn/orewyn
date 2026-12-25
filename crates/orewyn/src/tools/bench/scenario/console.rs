//! The commands of a scenario.

use serde::{Deserialize, Serialize};

use super::{Count, one};

/// A command that the runner types over RCON while the players play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Console {
    /// The tick of the run.
    pub at: u32,
    /// The command. `{i}` is the index of the copy; `{col}` and `{row}` lay the
    /// copies out in rows of [`ROW`].
    pub run: String,
    /// How often it runs, each time with the next `{i}`.
    #[serde(default = "one")]
    pub times: Count,
}

/// The copies in one row of `{col}` and `{row}`.
const ROW: u64 = 32;

impl Console {
    /// The commands at `size`.
    pub fn lines(&self, size: u64) -> impl Iterator<Item = String> + '_ {
        (0..self.times.eval(size)).map(|i| {
            self.run
                .replace("{i}", &i.to_string())
                .replace("{col}", &(i % ROW).to_string())
                .replace("{row}", &(i / ROW).to_string())
        })
    }
}
