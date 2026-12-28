//! The entries that are added, checked and ordered.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_model::wire::{Encode as _, Nbt};
use orewyn_storage::json::from_json;
use serde_json::Value;

use crate::form::Check;
use crate::{Known, MAX_ENTRIES, MAX_REGISTRY_BYTES, REGISTRIES, forms, full, valid_id};

/// The longest string of an entry.
const MAX_STRING: usize = i16::MAX as usize;

/// An entry that asks to be added.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// One of [`REGISTRIES`].
    pub registry: String,
    /// Its full ID.
    pub id: String,
    /// The file's content, or why it has none.
    pub json: Result<Value, String>,
}

/// An entry that is left out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The registry that it asked for.
    pub registry: String,
    /// Its full ID.
    pub id: String,
    /// What is wrong with it.
    pub why: String,
}

/// What [`load`] made of the entries.
#[derive(Debug, Default)]
pub struct Added {
    /// Each registry's entries, sorted by ID, as clients are sent them.
    pub entries: BTreeMap<String, Vec<(String, Nbt)>>,
    /// The entries that are left out.
    pub refused: Vec<Refused>,
}

/// The registry data with the entries that are added now.
struct With<'a> {
    base: &'a dyn Known,
    added: BTreeSet<(String, String)>,
}

impl Known for With<'_> {
    fn entry(&self, registry: &str, id: &str) -> bool {
        self.base.entry(registry, id) || self.added.contains(&(registry.to_owned(), id.to_owned()))
    }

    fn tag(&self, registry: &str, tag: &str) -> bool {
        self.base.tag(registry, tag)
    }

    fn property(&self, block: &str, name: &str, value: &str) -> bool {
        self.base.property(block, name, value)
    }
}

/// The value as clients are sent it. `known` has the other added entries too.
fn checked(candidate: &Candidate, known: &dyn Known) -> Result<Nbt, String> {
    let registry = candidate.registry.as_str();
    let form = forms::of(registry).ok_or("orewyn does not add to this registry")?;
    if !valid_id(&candidate.id) {
        return Err("its name is no ID".into());
    }
    let json = candidate.json.as_ref().map_err(Clone::clone)?;
    if !short(json) {
        return Err(format!("a string is longer than {MAX_STRING} bytes"));
    }
    Check::new(known).value(&form, json)?;
    let sent = if registry == "worldgen/biome" {
        &forms::sent_biome(json)
    } else {
        json
    };
    from_json(sent).ok_or_else(|| "it cannot be sent".into())
}

/// Whether every string and key can be written as one of NBT.
fn short(value: &Value) -> bool {
    match value {
        Value::String(s) => s.len() <= MAX_STRING,
        Value::Array(items) => items.iter().all(short),
        Value::Object(map) => map.iter().all(|(k, v)| k.len() <= MAX_STRING && short(v)),
        _ => true,
    }
}

fn size(nbt: &Nbt) -> usize {
    let mut bytes = Vec::new();
    nbt.encode(&mut bytes);
    bytes.len()
}

/// Checks the candidates, which may name each other, and keeps the limits. Those that stay are
/// sorted by ID. `known` is the vanilla data with the packs' tags. The last candidate of an
/// ID wins.
#[must_use]
pub fn load(candidates: Vec<Candidate>, known: &dyn Known) -> Added {
    let mut by_id = BTreeMap::new();
    for c in candidates {
        by_id.insert((c.registry.clone(), full(&c.id)), c);
    }
    let mut out = Added::default();
    let mut accepted: BTreeMap<(String, String), Nbt> = BTreeMap::new();
    // An entry that names one that is refused is refused too, so go round until none is.
    loop {
        let with = With {
            base: known,
            added: by_id.keys().cloned().collect(),
        };
        let mut refused = Vec::new();
        accepted.clear();
        for (key, candidate) in &by_id {
            let replaces = known.entry(&key.0, &key.1);
            let result = if replaces {
                Err("it would replace one of vanilla's entries".into())
            } else {
                checked(candidate, &with)
            };
            match result {
                Ok(nbt) => {
                    accepted.insert(key.clone(), nbt);
                }
                Err(why) => refused.push((key.clone(), why)),
            }
        }
        if refused.is_empty() {
            break;
        }
        for ((registry, id), why) in refused {
            by_id.remove(&(registry.clone(), id.clone()));
            out.refused.push(Refused { registry, id, why });
        }
    }
    limit(accepted, &mut out);
    out
}

fn limit(accepted: BTreeMap<(String, String), Nbt>, out: &mut Added) {
    let mut count = 0;
    let mut bytes: BTreeMap<String, usize> = BTreeMap::new();
    for ((registry, id), nbt) in accepted {
        let total = bytes.entry(registry.clone()).or_default();
        let with_this = total.saturating_add(size(&nbt)).saturating_add(id.len());
        let why = if count >= MAX_ENTRIES {
            Some(format!("there are more than {MAX_ENTRIES} added entries"))
        } else if with_this > MAX_REGISTRY_BYTES {
            Some(format!(
                "the registry has more than {MAX_REGISTRY_BYTES} bytes of added entries"
            ))
        } else {
            None
        };
        if let Some(why) = why {
            out.refused.push(Refused { registry, id, why });
            continue;
        }
        *total = with_this;
        count += 1;
        out.entries.entry(registry).or_default().push((id, nbt));
    }
    debug_assert!(out.entries.keys().all(|r| REGISTRIES.contains(&r.as_str())));
}
