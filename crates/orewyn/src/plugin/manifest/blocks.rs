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

#[cfg(test)]
mod tests {
    use crate::plugin::Manifest;

    fn parse(permission: &str, blocks: &str) -> Result<Manifest, String> {
        let text = format!(
            "id = \"a:b\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
             [permissions]\nrequest = [{permission}]\n[blocks]\n{blocks}\n"
        );
        Manifest::parse(&text).map_err(|e| e.to_string())
    }

    #[test]
    fn a_claim_names_a_block_and_a_hook_and_needs_the_permission() {
        let held = "\"host:blocks/behaviour\"";
        let wheat = "\"minecraft:wheat\" = [\"random-tick\"]";
        assert!(parse(held, wheat).is_ok());
        let cases = [
            ("", wheat, "needs the permission"),
            (held, "wheat = [\"random-tick\"]", "is not a block"),
            (held, "\"minecraft:wheat\" = []", "claims no hook"),
            (held, "\"minecraft:wheat\" = [\"use\"]", "unknown variant"),
        ];
        for (permission, blocks, why) in cases {
            let error = parse(permission, blocks).expect_err(blocks);
            assert!(error.contains(why), "{error}");
        }
    }
}
