//! The enchantments that data packs and plugins add. A fight runs those of their effects
//! that it runs for one of vanilla's: an effect has the form and the requirements of one of
//! vanilla's, and only its numbers are its own. The log names the others.

use std::path::Path;

use serde_json::{Map, Value};

use super::{Entry, parse, tools};
use crate::kernel::combat::source::DamageTag;

/// The components whose list the core reads only the first of.
const ONE: [&str; 15] = [
    "damage_protection",
    "damage",
    "smash_damage_per_fallen_block",
    "knockback",
    "armor_effectiveness",
    "post_attack",
    "post_piercing_attack",
    "projectile_spawned",
    "projectile_piercing",
    "projectile_spread",
    "projectile_count",
    "trident_return_acceleration",
    "repair_with_xp",
    "fishing_time_reduction",
    "fishing_luck_bonus",
];

/// What vanilla's enchantments have and no engine of the core runs.
const NOT_RUN: [&str; 3] = ["equipment_drops", "mob_experience", "tick"];

/// The components that only the client runs, from the data that it is sent.
const CLIENT: [&str; 2] = ["crossbow_charging_sounds", "trident_sound"];

/// The effects that the core does not run where vanilla's enchantments have them.
const UNRUN_EFFECTS: [&str; 2] = ["minecraft:apply_mob_effect", "minecraft:change_item_damage"];

/// The keys whose string is an ID, which may leave `minecraft:` out.
const IDS: [&str; 7] = [
    "type",
    "attribute",
    "entity_type",
    "id",
    "sound",
    "entity",
    "damage_type",
];

/// The keys whose number is the enchantment's own, also one that grows with the level.
const LEVELLED: [&str; 8] = [
    "value",
    "amount",
    "magnitude",
    "numerator",
    "denominator",
    "duration",
    "min_damage",
    "max_damage",
];

/// The keys whose plain number is the enchantment's own.
const PLAIN: [&str; 4] = ["factor", "added", "max", "values"];

/// The effects of vanilla's enchantments, as canonical JSON.
pub(super) struct Known(Vec<Value>);

impl Known {
    pub(super) fn new(vanilla: &[Value]) -> Self {
        Self(vanilla.iter().map(|v| canonical("", v)).collect())
    }

    /// The values of the enchantment `id` with the file `file`.
    pub(super) fn entry(&self, id: &str, file: &Value) -> Entry {
        let (run, mut left) = self.split(&canonical("", file));
        let entry = parse(Path::new(id), &run).unwrap_or_else(|e| {
            left = vec![e.to_string()];
            Entry::default()
        });
        if !left.is_empty() {
            tracing::warn!(
                file.path = %format_args!("enchantment/{id}"),
                exception.message = %left.join(", "),
                "the core does not run some effects of an added enchantment"
            );
        }
        entry
    }

    /// The file with the effects that run, and the names of the others.
    fn split(&self, file: &Value) -> (Value, Vec<String>) {
        let mut run = Map::new();
        let mut left = Vec::new();
        let effects = file["effects"].as_object().into_iter().flatten();
        for (key, value) in effects {
            let name = key.strip_prefix("minecraft:").unwrap_or(key);
            let key = format!("minecraft:{name}");
            if CLIENT.contains(&name) {
                continue;
            }
            let Some(list) = value.as_array() else {
                if self.all(&key).any(|theirs| shape(theirs) == shape(value)) {
                    run.insert(key, value.clone());
                } else {
                    left.push(key);
                }
                continue;
            };
            let mut kept = Vec::new();
            for effect in list {
                let room = kept.is_empty() || !ONE.contains(&name);
                if room && self.runs(name, &key, effect) {
                    kept.push(effect.clone());
                } else {
                    left.push(named(&key, effect));
                }
            }
            run.insert(key, Value::Array(kept));
        }
        let mut file = file.clone();
        file["effects"] = Value::Object(run);
        (file, left)
    }

    /// The component `key` of each of vanilla's.
    fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Value> {
        self.0
            .iter()
            .filter_map(move |file| file["effects"].get(key))
    }

    /// Whether the core runs this entry of the component `name`.
    fn runs(&self, name: &str, key: &str, effect: &Value) -> bool {
        let kind = effect["effect"]["type"].as_str().unwrap_or_default();
        if NOT_RUN.contains(&name) || UNRUN_EFFECTS.contains(&kind) {
            return false;
        }
        match name {
            "attributes" => {
                let read = tools::attribute(Path::new(""), effect);
                let sweeps = effect["attribute"] == "minecraft:sweeping_damage_ratio";
                read.is_ok_and(|a| a.is_some() || sweeps)
            }
            "damage_protection" if protects(effect) => true,
            _ => {
                let theirs = self.all(key).filter_map(Value::as_array).flatten();
                theirs.into_iter().any(|t| shape(t) == shape(effect))
            }
        }
    }
}

/// How the log names an effect that does not run.
fn named(key: &str, effect: &Value) -> String {
    let kind = effect["effect"]["type"].as_str();
    kind.map_or_else(|| key.to_owned(), |kind| format!("{key} ({kind})"))
}

/// Whether a protection is one that the core can tell: against all damage, or against that
/// with one tag that it knows.
fn protects(entry: &Value) -> bool {
    let added = shape(&entry["effect"])
        == shape(&serde_json::json!({
            "type": "minecraft:add",
            "value": 0
        }));
    let requirements = &entry["requirements"];
    if requirements.is_null() {
        return added;
    }
    let Some(tags) = requirements["predicate"]["tags"].as_array() else {
        return false;
    };
    let plain = requirements["type"] == "minecraft:damage_source_properties"
        && requirements["predicate"]
            .as_object()
            .is_some_and(|p| p.len() == 1);
    let mut wanted = 0;
    let known = tags.iter().all(|tag| {
        let id = tag["id"].as_str().unwrap_or_default();
        let name = id.trim_start_matches('#').trim_start_matches("minecraft:");
        if tag["expected"] == true {
            wanted += 1;
            DamageTag::ALL.iter().any(|(_, file)| *file == name)
        } else {
            name == "bypasses_invulnerability"
        }
    });
    added && plain && known && wanted <= 1
}

/// `value` with `minecraft:` in front of each ID that leaves it out.
fn canonical(key: &str, value: &Value) -> Value {
    match value {
        Value::String(s) if IDS.contains(&key) && !s.contains(':') => {
            let (tag, name) = s.strip_prefix('#').map_or(("", s.as_str()), |n| ("#", n));
            Value::String(format!("{tag}minecraft:{name}"))
        }
        Value::Array(items) => items.iter().map(|i| canonical(key, i)).collect(),
        Value::Object(map) => {
            let fields = map.iter().map(|(k, v)| {
                let plain = k.strip_prefix("minecraft:").unwrap_or(k);
                (k.clone(), canonical(plain, v))
            });
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

/// `value` without the numbers that are an enchantment's own.
fn shape(value: &Value) -> Value {
    match value {
        Value::Array(items) => items.iter().map(shape).collect(),
        Value::Object(map) => {
            // The core has these numbers in its code.
            let fixed = map
                .get("type")
                .is_some_and(|t| t == "minecraft:set" || t == "minecraft:change_item_damage");
            let fields = map.iter().map(|(key, v)| {
                let own = !fixed && is_own(key, v);
                let v = if own { Value::from("number") } else { shape(v) };
                (key.clone(), v)
            });
            Value::Object(fields.collect())
        }
        Value::Number(n) => Value::from(n.as_f64()),
        other => other.clone(),
    }
}

fn is_own(key: &str, value: &Value) -> bool {
    let linear = value["type"] == "minecraft:linear";
    let numbers = value
        .as_array()
        .is_some_and(|all| all.iter().all(Value::is_number));
    (LEVELLED.contains(&key) && (value.is_number() || linear))
        || (PLAIN.contains(&key) && (value.is_number() || numbers))
}
