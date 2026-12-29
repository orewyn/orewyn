//! The form in which a registry is stored in the prepared data file: each text and each list
//! of properties once, so that reading it shares them as reading the report does
//! ([ADR-2971](../../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).
//! The block entities are not stored: they are set from other reports.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{BlockRegistry, Properties, StateInfo};
use crate::world::prelude::*;

#[derive(Serialize, Deserialize)]
struct Stored {
    names: Vec<String>,
    texts: Vec<String>,
    /// Each list of properties as indexes into `texts`.
    lists: Vec<Vec<(u32, u32)>>,
    /// Each state in the order of the IDs: its block, its list and whether it is the default.
    states: Vec<(u32, u32, bool)>,
}

/// The index of `key`, which is added to `all` when it is new.
fn index<K: Ord + Copy, T>(
    seen: &mut BTreeMap<K, u32>,
    all: &mut Vec<T>,
    key: K,
    new: impl FnOnce() -> T,
) -> u32 {
    *seen.entry(key).or_insert_with(|| {
        all.push(new());
        u32::try_from(all.len() - 1).unwrap_or(u32::MAX)
    })
}

impl Serialize for BlockRegistry {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let (mut texts, mut lists, mut states) = (Vec::new(), Vec::new(), Vec::new());
        let (mut seen_texts, mut seen_lists) = (BTreeMap::new(), BTreeMap::new());
        for state in &self.inner.states {
            let list = index(&mut seen_lists, &mut lists, &*state.properties, || {
                state
                    .pairs()
                    .map(|(k, v)| {
                        let k = index(&mut seen_texts, &mut texts, k, || k.to_owned());
                        let v = index(&mut seen_texts, &mut texts, v, || v.to_owned());
                        (k, v)
                    })
                    .collect()
            });
            states.push((state.block, list, state.default));
        }
        let names = self.inner.names.clone();
        Stored {
            names,
            texts,
            lists,
            states,
        }
        .serialize(to)
    }
}

impl<'de> Deserialize<'de> for BlockRegistry {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let stored = Stored::deserialize(from)?;
        let none = || D::Error::custom("an index of nothing");
        let texts: Vec<Arc<str>> = stored.texts.into_iter().map(Arc::from).collect();
        let text = |i: u32| texts.get(i as usize).map(Arc::clone).ok_or_else(none);
        let lists = stored
            .lists
            .into_iter()
            .map(|list| {
                list.into_iter()
                    .map(|(k, v)| Ok((text(k)?, text(v)?)))
                    .collect::<Result<Vec<_>, D::Error>>()
                    .map(Properties::from)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let states = stored
            .states
            .into_iter()
            .map(|(block, list, default)| {
                let properties = lists.get(list as usize).map(Arc::clone);
                Ok(StateInfo {
                    block,
                    properties: properties.ok_or_else(none)?,
                    default,
                })
            })
            .collect::<Result<_, D::Error>>()?;
        Self::from_states(stored.names, states).map_err(D::Error::custom)
    }
}
