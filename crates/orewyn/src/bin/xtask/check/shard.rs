//! The part of the tests that one runner of the merge queue takes.

use anyhow::{Context, Result};

/// The variable that names the shard, such as `2/4`.
const SHARD: &str = "OREWYN_SHARD";

/// One part of the tests, or all of them. Only the first part runs what cannot
/// be split: doc tests, templates and skill examples.
pub(super) struct Shard(Option<(String, bool)>);

impl Shard {
    pub(super) fn from_env() -> Result<Self> {
        match std::env::var(SHARD) {
            Ok(value) => Self::parse(&value),
            Err(_) => Ok(Self(None)),
        }
    }

    fn parse(value: &str) -> Result<Self> {
        let (part, _) = value
            .split_once('/')
            .with_context(|| format!("{SHARD} is not part/count: {value:?}"))?;
        Ok(Self(Some((format!("slice:{value}"), part == "1"))))
    }

    /// The arguments for `cargo nextest run`.
    pub(super) fn args(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .flat_map(|(slice, _)| ["--partition", slice.as_str()])
    }

    pub(super) fn is_first(&self) -> bool {
        self.0.as_ref().is_none_or(|(_, first)| *first)
    }
}

#[cfg(test)]
mod tests {
    use super::Shard;

    #[test]
    fn a_later_shard_takes_its_slice_and_no_unsplit_step() {
        let shard = Shard::parse("2/4").unwrap();
        assert_eq!(
            shard.args().collect::<Vec<_>>(),
            ["--partition", "slice:2/4"]
        );
        assert!(!shard.is_first());
        assert!(Shard::parse("1/4").unwrap().is_first());
        assert!(Shard::parse("2").is_err());
    }
}
