//! `[plugin.items]`: the items that a plugin makes edible or drinkable, and whose use it decides
//! ([ADR-3377](../../../../docs/adr/ADR-3377-a-plugin-claims-the-use-of-an-item.md)).

use serde::Deserialize;

use crate::plugin::manifest::{Manifest, is_identifier};

/// The permission that a claim needs.
const PERMISSION: &str = "host:items/behaviour";

/// The longest use of vanilla, in ticks.
const MOST_TICKS: u32 = 72_000;

/// How a player eats or drinks an item that a plugin claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ItemClaim {
    /// Ticks of use before it is consumed.
    pub ticks: u32,
    /// Whether the food bar must have room for it.
    pub needs_hunger: bool,
    /// Whether it is used up and leaves its bowl or bottle.
    pub use_up: bool,
}

impl Default for ItemClaim {
    fn default() -> Self {
        Self {
            ticks: 32,
            needs_hunger: false,
            use_up: true,
        }
    }
}

/// What is wrong with the items of a manifest, if anything.
pub(super) fn check(m: &Manifest) -> Result<(), String> {
    if m.items.is_empty() {
        return Ok(());
    }
    if !m.permissions.request.contains(PERMISSION) {
        return Err(format!("[items] needs the permission `{PERMISSION}`"));
    }
    for (item, claim) in &m.items {
        if !is_identifier(item) {
            return Err(format!(
                "[items] `{item}` is not an item, such as `minecraft:golden_apple`"
            ));
        }
        if !(1..=MOST_TICKS).contains(&claim.ticks) {
            return Err(format!("[items] `{item}` needs 1 to {MOST_TICKS} ticks"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::plugin::Manifest;

    fn parse(permission: &str, items: &str) -> Result<Manifest, String> {
        let text = format!(
            "id = \"a:b\"\nversion = \"1.0.0\"\n\
             [permissions]\nrequest = [{permission}]\n[items]\n{items}\n"
        );
        Manifest::parse(&text).map_err(|e| e.to_string())
    }

    #[test]
    fn a_claim_names_an_item_a_time_and_needs_the_permission() {
        let held = "\"host:items/behaviour\"";
        let stick = "\"minecraft:stick\" = { ticks = 20 }";
        assert!(parse(held, stick).is_ok());
        let cases = [
            ("", stick, "needs the permission"),
            (held, "stick = {}", "is not an item"),
            (held, "\"minecraft:stick\" = { ticks = 0 }", "needs 1 to"),
            (
                held,
                "\"minecraft:stick\" = { eat = true }",
                "unknown field",
            ),
        ];
        for (permission, items, why) in cases {
            let error = parse(permission, items).expect_err(items);
            assert!(error.contains(why), "{error}");
        }
    }
}
