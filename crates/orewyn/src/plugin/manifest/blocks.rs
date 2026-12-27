//! `[plugin.blocks]`: the pairs of a vanilla block and a hook that a plugin claims
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

use std::fmt;

use serde::Deserialize;

use crate::plugin::manifest::{Manifest, is_identifier};

/// The permission that a claim needs.
const PERMISSION: &str = "host:blocks/behaviour";

/// What happens to a block. Each pair of a block and a hook has at most one plugin; a pair
/// that no plugin claims keeps the rule of the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlockHook {
    /// A random tick picked the block.
    RandomTick,
    /// A tick that was scheduled for the block is due.
    ScheduledTick,
    /// A neighbour of the block changed.
    NeighbourChange,
    /// The block is told to take its shape from a neighbour.
    Shape,
    /// The block was set.
    Placing,
    /// The block is gone.
    Removing,
    /// A player right-clicks the block.
    Use,
    /// A block event of the block is due.
    BlockEvent,
    /// An entity is in the block.
    EntityContact,
    /// A furnace, blast furnace or smoker needs to know what its input becomes.
    Smelt,
    /// A brewing stand needs to know what its bottles become.
    Brew,
    /// An enchanting table needs its three offers.
    Enchant,
    /// A smithing table needs to know what its three inputs make.
    Smith,
    /// An anvil needs to know what its inputs make and what it costs.
    Forge,
    /// An active beacon needs to know what it gives to whom.
    Beacon,
    /// An active conduit needs to know what it gives to whom.
    Conduit,
}

impl BlockHook {
    /// The number of hooks.
    #[cfg(feature = "instance")]
    pub(crate) const COUNT: usize = 14;

    const fn name(self) -> &'static str {
        match self {
            Self::RandomTick => "random-tick",
            Self::ScheduledTick => "scheduled-tick",
            Self::NeighbourChange => "neighbour-change",
            Self::Shape => "shape",
            Self::Placing => "placing",
            Self::Removing => "removing",
            Self::Use => "use",
            Self::BlockEvent => "block-event",
            Self::EntityContact => "entity-contact",
            Self::Smelt => "smelt",
            Self::Brew => "brew",
            Self::Enchant => "enchant",
            Self::Smith => "smith",
            Self::Forge => "forge",
            Self::Beacon => "beacon",
            Self::Conduit => "conduit",
        }
    }

    /// Whether the hook is a question of a station, answered by `orewyn:block/station`.
    #[cfg(feature = "instance")]
    pub(crate) const fn station(self) -> bool {
        matches!(
            self,
            Self::Smelt
                | Self::Brew
                | Self::Enchant
                | Self::Smith
                | Self::Forge
                | Self::Beacon
                | Self::Conduit
        )
    }

    /// The function of `orewyn:block/behaviour` or `orewyn:block/station` for the hook.
    #[cfg(feature = "instance")]
    pub(crate) const fn export(self) -> &'static str {
        match self {
            Self::RandomTick => "random-ticks",
            Self::ScheduledTick => "scheduled-ticks",
            Self::NeighbourChange => "neighbour-changes",
            Self::Shape => "shapes",
            Self::Placing => "placings",
            Self::Removing => "removings",
            Self::Use => "use-block",
            Self::BlockEvent => "block-events",
            Self::EntityContact => "entity-contacts",
            Self::Smelt => "smelt",
            Self::Brew => "brew",
            Self::Enchant => "offers",
            Self::Smith => "smith",
            Self::Forge => "forge",
            Self::Beacon => "beacon",
            Self::Conduit => "conduit",
        }
    }
}

impl fmt::Display for BlockHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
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
            "id = \"a:b\"\nversion = \"1.0.0\"\n\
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
            (held, "\"minecraft:wheat\" = [\"mine\"]", "unknown variant"),
        ];
        for (permission, blocks, why) in cases {
            let error = parse(permission, blocks).expect_err(blocks);
            assert!(error.contains(why), "{error}");
        }
    }
}
