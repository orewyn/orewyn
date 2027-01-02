//! `[plugin.blocks]`: the pairs of a vanilla block and a hook that a plugin claims
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

use std::fmt;

use serde::Deserialize;

use crate::plugin::manifest::{Manifest, is_identifier};

/// The permission that a claim needs.
const PERMISSION: &str = "host:blocks/behaviour";

/// Declares the hooks with their names in a manifest. The tables of the claims hold one entry
/// for each, so their number comes from this list and cannot fall behind it.
macro_rules! hooks {
    ($($(#[$doc:meta])* $hook:ident = $name:literal => $export:literal,)*) => {
        /// What happens to a block. Each pair of a block and a hook has at most one plugin; a pair
        /// that no plugin claims keeps the rule of the core.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum BlockHook {
            $($(#[$doc])* $hook,)*
        }

        impl BlockHook {
            /// The number of hooks.
            #[cfg(feature = "instance")]
            pub const COUNT: usize = [$(Self::$hook),*].len();

            /// The function of `orewyn:block/behaviour` or `orewyn:block/station` for the hook.
            #[cfg(feature = "instance")]
            #[must_use]
            pub const fn export(self) -> &'static str {
                match self {
                    $(Self::$hook => $export,)*
                }
            }

            const fn name(self) -> &'static str {
                match self {
                    $(Self::$hook => $name,)*
                }
            }
        }
    };
}

hooks! {
    /// A random tick picked the block.
    RandomTick = "random-tick" => "random-ticks",
    /// A tick that was scheduled for the block is due.
    ScheduledTick = "scheduled-tick" => "scheduled-ticks",
    /// A neighbour of the block changed.
    NeighbourChange = "neighbour-change" => "neighbour-changes",
    /// The block is told to take its shape from a neighbour.
    Shape = "shape" => "shapes",
    /// The block was set.
    Placing = "placing" => "placings",
    /// The block is gone.
    Removing = "removing" => "removings",
    /// A player right-clicks the block.
    Use = "use" => "use-block",
    /// A player holds an item in use on the block; also `held-steps` and `held-ends`.
    HeldUse = "held-use" => "hold-use",
    /// A block event of the block is due.
    BlockEvent = "block-event" => "block-events",
    /// An entity is in the block.
    EntityContact = "entity-contact" => "entity-contacts",
    /// A block that moves at the block goes on by one tick.
    MovingTick = "moving-tick" => "moving-ticks",
    /// The book on the block, a lectern, turned to another page.
    PageTurn = "page-turn" => "page-turns",
    /// A player or a mob is on the block.
    StepOn = "step-on" => "step-ons",
    /// A player or a mob landed on the block after a fall.
    FallOn = "fall-on" => "fall-ons",
    /// The block, powder snow, put out a burning player, mob or arrow.
    Douse = "douse" => "douses",
    /// The tick of the block entity of the block, in every game tick.
    BlockEntityTick = "block-entity-tick" => "block-entity-ticks",
    /// A dispenser that faces the block gives out an item.
    Dispense = "dispense" => "dispense",
    /// A hopper, a dropper or a plugin puts an item into the composter.
    Compost = "compost" => "compost",
    /// A furnace, blast furnace or smoker needs to know what its input becomes.
    Smelt = "smelt" => "smelt",
    /// A brewing stand needs to know what its bottles become.
    Brew = "brew" => "brew",
    /// An enchanting table needs its three offers.
    Enchant = "enchant" => "offers",
    /// A smithing table needs to know what its three inputs make.
    Smith = "smith" => "smith",
    /// An anvil needs to know what its inputs make and what it costs.
    Forge = "forge" => "forge",
    /// A grindstone needs to know what its two inputs make and what experience that gives.
    Grind = "grind" => "grind",
    /// A loom needs to know what its inputs and the chosen pattern make.
    Weave = "weave" => "weave",
    /// A cartography table needs to know what it does with its map.
    Chart = "chart" => "chart",
    /// An active beacon needs to know what it gives to whom.
    Beacon = "beacon" => "beacon",
    /// An active conduit needs to know what it gives to whom.
    Conduit = "conduit" => "conduit",
    /// Bone meal reaches the block.
    BoneMeal = "bone-meal" => "bone-meal",
    /// A plugin asks for the whole tree of the block.
    GrowTree = "grow-tree" => "grow-tree",
    /// The block is the head that a player or a dispenser sets to build something of blocks.
    Build = "build" => "build",
    /// A projectile hits the block.
    ProjectileHit = "projectile-hit" => "projectile-hit",
    /// A lightning bolt strikes the block.
    LightningStrike = "lightning-strike" => "lightning-strike",
    /// A container that has a loot table is about to be filled. A claim may name a cart or a
    /// chest boat too, such as `minecraft:chest_minecart`.
    Loot = "loot" => "fill-loot",
    /// A position that a plugin asked to visit (`host:blocks/write.visit`). No manifest claims
    /// it.
    #[serde(skip_deserializing)]
    Visit = "visit" => "visits",
}

impl BlockHook {
    /// Whether the hook is a question of a station, answered by `orewyn:block/station`.
    #[cfg(feature = "instance")]
    #[must_use]
    pub const fn station(self) -> bool {
        matches!(
            self,
            Self::Smelt
                | Self::Brew
                | Self::Enchant
                | Self::Smith
                | Self::Forge
                | Self::Grind
                | Self::Weave
                | Self::Chart
                | Self::Beacon
                | Self::Conduit
                | Self::Loot
        )
    }
}

impl fmt::Display for BlockHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What is wrong with the claims of a manifest, if anything.
pub(super) fn check(m: &Manifest) -> Result<(), String> {
    let claims = [
        (!m.blocks.is_empty(), "[blocks]"),
        (m.weather_ticks, "`weather-ticks`"),
    ];
    let refused = claims.iter().find(|(claimed, _)| *claimed);
    if let Some((_, key)) = refused
        && !m.permissions.request.contains(PERMISSION)
    {
        return Err(format!("{key} needs the permission `{PERMISSION}`"));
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
    use crate::plugin::{Manifest, weather_conflicts};

    fn parse(permission: &str, blocks: &str) -> Result<Manifest, String> {
        let text = format!(
            "id = \"a:b\"\nversion = \"1.0.0\"\n\
             [permissions]\nrequest = [{permission}]\n[blocks]\n{blocks}\n"
        );
        Manifest::parse(&text).map_err(|e| e.to_string())
    }

    /// The beacon and the conduit came after a number written by hand, so their claims were
    /// dropped.
    #[cfg(feature = "instance")]
    #[test]
    fn the_tables_have_room_for_the_last_hook() {
        use super::BlockHook;
        assert!((BlockHook::Conduit as usize) < BlockHook::COUNT);
    }

    #[test]
    fn a_claim_of_the_weather_ticks_needs_the_permission() {
        let parse = |permission: &str| {
            let text = format!(
                "id = \"a:b\"\nversion = \"1.0.0\"\nweather-ticks = true\n\
                 [permissions]\nrequest = [{permission}]\n"
            );
            Manifest::parse(&text).map_err(|e| e.to_string())
        };
        assert!(parse("\"host:blocks/behaviour\"").is_ok_and(|m| m.claims()));
        let error = parse("").expect_err("no permission");
        assert!(error.contains("needs the permission"), "{error}");
        let one = parse("\"host:blocks/behaviour\"").expect("a claim");
        assert!(weather_conflicts(&[&one]).is_ok());
        let error = weather_conflicts(&[&one, &one]).expect_err("two claims");
        assert!(error.to_string().contains("both claim the weather ticks"));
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
