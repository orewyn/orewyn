//! `[plugin.blocks]`: the pairs of a vanilla block and a hook that a plugin claims
//! ([ADR i1532](../../../../docs/adr/i1532-plugins-give-blocks-their-behaviour.md)).

use std::fmt;

use serde::Deserialize;

use crate::plugin::manifest::{Manifest, is_identifier};

/// The permission that a claim needs.
const PERMISSION: &str = "host:blocks/behaviour";

/// What happens to a block. Each pair of a block and a hook has at most one plugin; a pair
/// that no plugin claims keeps the rule of the core. The other hooks of the ADR come later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlockHook {
    /// A random tick picked the block.
    RandomTick,
}

impl fmt::Display for BlockHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::RandomTick => "random-tick",
        })
    }
}

/// What is wrong with the claims of a manifest, if anything.
pub(super) fn check(m: &Manifest) -> Result<(), String> {
    if m.blocks.is_empty() {
        return Ok(());
    }
    if !m.permissions.request.contains(PERMISSION) {
        return Err(format!("[blocks] needs the permission `{PERMISSION}`"));
    }
    for (block, hooks) in &m.blocks {
        if !is_identifier(block) {
            return Err(format!(
                "[blocks] `{block}` is not a block, such as `minecraft:wheat`"
            ));
        }
        if hooks.is_empty() {
            return Err(format!("[blocks] `{block}` claims no hook"));
        }
    }
    Ok(())
}
