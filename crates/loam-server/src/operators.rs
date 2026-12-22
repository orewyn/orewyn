//! The operators of the instance, from vanilla's `ops.json`
//! ([ADR 0129](../../../docs/adr/0129-operator-levels.md)).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context as _, ensure};
use serde::Deserialize;
use uuid::Uuid;

/// One entry of `ops.json`. Vanilla also writes `name` and
/// `bypassesPlayerLimit`; the UUID identifies the player.
#[derive(Debug, Deserialize)]
struct Operator {
    uuid: Uuid,
    level: u8,
}

fn parse(text: &str) -> anyhow::Result<BTreeMap<Uuid, u8>> {
    let list: Vec<Operator> = serde_json::from_str(text)?;
    list.into_iter()
        .map(|o| {
            ensure!(
                (1..=4).contains(&o.level),
                "the operator {} has level {}; a level is 1 to 4",
                o.uuid,
                o.level
            );
            Ok((o.uuid, o.level))
        })
        .collect()
}

/// Reads `ops.json` once, at start. A missing file means no operators.
///
/// `ponytail:` read once. Upgrade path: the `op` and `deop` commands of 0.2.4
/// change the list in the running instance and write the file.
///
/// # Errors
///
/// The file cannot be read, is not the vanilla shape or has a level outside 1 to 4.
pub(crate) fn load(path: &Path) -> anyhow::Result<BTreeMap<Uuid, u8>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    parse(&text).with_context(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vanilla_entry_gives_its_level() {
        let text = r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","level":4,"bypassesPlayerLimit":false}]"#;
        let ops = parse(text).map(|m| m.into_values().collect::<Vec<_>>());
        assert_eq!(ops.ok(), Some(vec![4]));
    }

    #[test]
    fn a_level_over_four_is_refused() {
        let text = r#"[{"uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","level":5}]"#;
        assert!(parse(text).is_err());
    }
}
