//! The `[spawns]` table of a manifest: the rules of the mobs of a plugin, by the vanilla
//! type that each looks like
//! ([ADR i1530](../../../../../docs/adr/i1530-one-plugin-runs-every-mob.md)).

use std::collections::BTreeMap;
use std::fmt;

use orewyn_shared::world::spawning::{Category, SpawnRule};
use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::plugin::error::ManifestError;

/// The most rules of one plugin, and the most entries of each list of a rule.
const MAX_RULES: usize = 256;
const MAX_BIOMES: usize = 128;
const MAX_STRUCTURES: usize = 64;
const MAX_BLOCKS: usize = 64;
/// The most of one group, and the largest weight.
const MAX_GROUP: u32 = 16;
const MAX_WEIGHT: u32 = 10_000;

/// The rules of one type: one table, or `[[spawns.<type>]]` for several.
pub(super) struct RawSpawns(Vec<RawSpawn>);

impl<'de> Deserialize<'de> for RawSpawns {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        input.deserialize_any(OneOrMany)
    }
}

struct OneOrMany;

impl<'de> Visitor<'de> for OneOrMany {
    type Value = RawSpawns;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a spawn rule or a list of spawn rules")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<RawSpawns, A::Error> {
        let one = RawSpawn::deserialize(MapAccessDeserializer::new(map))?;
        Ok(RawSpawns(vec![one]))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<RawSpawns, A::Error> {
        Vec::deserialize(SeqAccessDeserializer::new(seq)).map(RawSpawns)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSpawn {
    category: String,
    #[serde(default)]
    biomes: Vec<String>,
    #[serde(default)]
    structures: Vec<String>,
    #[serde(default)]
    blocks: Vec<String>,
    #[serde(default = "default_height")]
    height: [i32; 2],
    #[serde(default = "default_light", rename = "light")]
    light: [u8; 2],
    #[serde(default = "default_light", rename = "sky-light")]
    sky_light: [u8; 2],
    #[serde(default = "default_light", rename = "block-light")]
    block_light: [u8; 2],
    #[serde(default = "default_weight")]
    weight: u32,
    #[serde(default = "default_group")]
    group: [u32; 2],
}

const fn default_height() -> [i32; 2] {
    [i32::MIN, i32::MAX]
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

/// The checked rules, in the order of their types, those of one type as written.
pub(super) fn rules(
    plugin: &str,
    raw: BTreeMap<String, RawSpawns>,
) -> Result<Vec<SpawnRule>, ManifestError> {
    let invalid = |reason: String| ManifestError::Invalid {
        plugin: plugin.to_owned(),
        reason,
    };
    if raw.values().map(|r| r.0.len()).sum::<usize>() > MAX_RULES {
        return Err(invalid(format!("[spawns] has at most {MAX_RULES} rules")));
    }
    raw.into_iter()
        .flat_map(|(looks, spawns)| spawns.0.into_iter().map(move |s| (looks.clone(), s)))
        .map(|(looks, spawn)| {
            rule(&looks, spawn).map_err(|why| invalid(format!("[spawns.{looks}] {why}")))
        })
        .collect()
}

/// `[least, most]` of a light, both at most 15.
fn light(key: &str, [least, most]: [u8; 2]) -> Result<(u8, u8), String> {
    if least > most || most > 15 {
        return Err(format!("{key} is `[least, most]`, each 0 to 15"));
    }
    Ok((least, most))
}

/// The list `key` has at most `most` entries.
fn at_most(key: &str, list: &[String], most: usize) -> Result<(), String> {
    if list.len() > most {
        return Err(format!("{key} has at most {most} entries"));
    }
    Ok(())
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
    if raw.biomes.is_empty() && raw.structures.is_empty() {
        return Err("needs biomes or structures".to_owned());
    }
    at_most("biomes", &raw.biomes, MAX_BIOMES)?;
    at_most("structures", &raw.structures, MAX_STRUCTURES)?;
    at_most("blocks", &raw.blocks, MAX_BLOCKS)?;
    let [low, high] = raw.height;
    if low > high {
        return Err("height is `[least, most]`".to_owned());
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
        structures: raw.structures,
        blocks: raw.blocks,
        height: (low, high),
        light: light("light", raw.light)?,
        sky_light: light("sky-light", raw.sky_light)?,
        block_light: light("block-light", raw.block_light)?,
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
    fn a_type_has_several_rules_as_a_list() {
        let text = format!(
            "id = \"a:one\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
             [permissions]\nrequest = [{WRITE}]\n\
             [[spawns.zombie]]\ncategory = \"monster\"\nbiomes = [\"minecraft:plains\"]\n\
             height = [-64, 0]\nblocks = [\"minecraft:stone\"]\n\
             [[spawns.zombie]]\ncategory = \"monster\"\nstructures = [\"minecraft:fortress\"]\n\
             block-light = [0, 0]\nsky-light = [0, 7]\n"
        );
        let rules = Manifest::parse(&text).map(|m| m.spawns).unwrap_or_default();
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].height, (-64, 0));
        assert_eq!(rules[1].structures, ["minecraft:fortress"]);
        assert_eq!((rules[1].block_light, rules[1].sky_light), ((0, 0), (0, 7)));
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
        let nowhere = parse(WRITE, "category = \"monster\"");
        assert!(nowhere.is_err_and(|e| e.contains("biomes or structures")));
        let unknown = parse(
            WRITE,
            "category = \"boss\"\nbiomes = [\"minecraft:plains\"]",
        );
        assert!(unknown.is_err_and(|e| e.contains("boss")));
    }
}
