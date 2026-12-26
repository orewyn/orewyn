//! The `orewyn:contract` mark in the doc comment of a WIT interface.

use anyhow::{Result, bail};

use crate::tools::witgen::model::Kind;

/// Reads the mark: `exclusive`, `shared`, `host` or `hook`, with `engine` before the
/// first two for a contract that the core defines
/// ([ADR-0076](../../../docs/adr/ADR-0076-the-engine-mark-in-wit.md)). `None` means the
/// interface is not a contract. `allow_engine` is false for the WIT of a plugin.
pub(crate) fn read(
    docs: &str,
    full: &str,
    in_root: bool,
    allow_engine: bool,
) -> Result<Option<(bool, Kind)>> {
    let mark = docs
        .lines()
        .find_map(|l| l.trim().strip_prefix("orewyn:contract "));
    let (engine, mark) = match mark.and_then(|m| m.strip_prefix("engine ")) {
        Some(rest) => (true, Some(rest.trim())),
        None => (false, mark),
    };
    if engine && !allow_engine {
        bail!(
            "{full}: `orewyn:contract engine` is only for the contracts of the core, in the `wit/` \
             folder of orewyn; a plugin cannot define an engine contract. Use `exclusive` or `shared`"
        );
    }
    let kind = match mark {
        Some("exclusive") => Kind::Exclusive,
        Some("shared") => Kind::Shared,
        Some("host") => Kind::Host,
        // An interface that only the host calls, with its own typed calls:
        // no contract trait is generated, the worlds still bind it for plugins.
        Some("hook") => return Ok(None),
        Some(other) => bail!("{full}: unknown orewyn:contract kind {other:?}"),
        None if in_root => return Ok(None),
        None => bail!("{full}: add `orewyn:contract exclusive|shared|host` to its doc comment"),
    };
    Ok(Some((engine, kind)))
}
