//! The `[spawns]` table of a manifest: one rule for each vanilla type that a mob of the
//! plugin looks like
//! ([ADR i0728](../../../../../docs/adr/i0728-plugin-mobs-join-the-spawn-cycle.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::spawning::{Category, SpawnRule};
use serde::Deserialize;

use crate::plugin::error::ManifestError;

/// The most rules of one plugin, and biomes of one rule.
const MAX_RULES: usize = 16;
const MAX_BIOMES: usize = 64;
/// The most of one group, and the largest weight.
const MAX_GROUP: u32 = 16;
const MAX_WEIGHT: u32 = 10_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSpawn {
    category: String,
    biomes: Vec<String>,
    #[serde(default = "default_light")]
    light: [u8; 2],
    #[serde(default = "default_weight")]
    weight: u32,
    #[serde(default = "default_group")]
    group: [u32; 2],
}

const fn default_light() -> [u8; 2] {
    [0, 15]
}

const fn default_weight() -> u32 {
    100
}

const fn default_group() -> [u32; 2] {
    [1, 1]
}

/// The checked rules, in the order of their types.
pub(super) fn rules(
    plugin: &str,
    raw: BTreeMap<String, RawSpawn>,
) -> Result<Vec<SpawnRule>, ManifestError> {
    let invalid = |reason: String| ManifestError::Invalid {
        plugin: plugin.to_owned(),
        reason,
    };
    if raw.len() > MAX_RULES {
        return Err(invalid(format!("[spawns] has at most {MAX_RULES} types")));
    }
    raw.into_iter()
        .map(|(looks, spawn)| {
            rule(&looks, spawn).map_err(|why| invalid(format!("[spawns.{looks}] {why}")))
        })
        .collect()
}

fn rule(looks: &str, raw: RawSpawn) -> Result<SpawnRule, String> {
    let looks = looks.strip_prefix("minecraft:").unwrap_or(looks);
    if looks.is_empty() || looks == "player" {
        return Err("names no type that a mob can look like".to_owned());
    }
    let category = Category::by_name(&raw.category).ok_or_else(|| {
        let known: Vec<&str> = Category::ALL.iter().map(|c| c.name()).collect();
        format!(
            "category `{}` is not one of {}",
            raw.category,
            known.join(", ")
        )
    })?;
    if raw.biomes.is_empty() || raw.biomes.len() > MAX_BIOMES {
        return Err(format!("biomes needs 1 to {MAX_BIOMES} entries"));
    }
    let [dark, bright] = raw.light;
    if dark > bright || bright > 15 {
        return Err("light is `[least, most]`, each 0 to 15".to_owned());
    }
    let [least, most] = raw.group;
    if least == 0 || least > most || most > MAX_GROUP {
        return Err(format!("group is `[least, most]`, each 1 to {MAX_GROUP}"));
    }
    if !(1..=MAX_WEIGHT).contains(&raw.weight) {
        return Err(format!("weight is 1 to {MAX_WEIGHT}"));
    }
    Ok(SpawnRule {
        looks: looks.to_owned(),
        category,
        weight: raw.weight,
        group: (least, most),
        biomes: raw.biomes,
        light: (dark, bright),
    })
}

#[cfg(test)]
mod tests {
    use crate::plugin::manifest::Manifest;

    fn parse(permissions: &str, spawn: &str) -> Result<Manifest, String> {
        let text = format!(
            "id = \"a:one\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
             [permissions]\nrequest = [{permissions}]\n[spawns.silverfish]\n{spawn}"
        );
        Manifest::parse(&text).map_err(|e| e.to_string())
    }

    const WRITE: &str = "\"host:entities/write\"";

    #[test]
    fn a_rule_takes_the_defaults_of_what_it_leaves_out() {
        let m = parse(
            WRITE,
            "category = \"monster\"\nbiomes = [\"#minecraft:is_forest\"]",
        );
        let rules = m.map(|m| m.spawns).unwrap_or_default();
        let rule = rules
            .first()
            .map(|r| (r.looks.as_str(), r.weight, r.group, r.light));
        assert_eq!(rule, Some(("silverfish", 100, (1, 1), (0, 15))));
    }

    #[test]
    fn a_rule_out_of_range_or_without_permission_is_refused() {
        let good = "category = \"monster\"\nbiomes = [\"minecraft:plains\"]\n";
        assert!(parse("", good).is_err_and(|e| e.contains("host:entities/write")));
        for (bad, says) in [
            ("light = [8, 7]", "light"),
            ("group = [0, 1]", "group"),
            ("weight = 0", "weight"),
        ] {
            let refused = parse(WRITE, &format!("{good}{bad}"));
            assert!(refused.is_err_and(|e| e.contains(says)), "{bad}");
        }
        let unknown = parse(
            WRITE,
            "category = \"boss\"\nbiomes = [\"minecraft:plains\"]",
        );
        assert!(unknown.is_err_and(|e| e.contains("boss")));
    }
}
