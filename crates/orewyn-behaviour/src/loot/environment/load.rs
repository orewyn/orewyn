//! Reading the dimension types, biomes and timelines of the vanilla data.

use std::path::Path;

use orewyn_datapack::Content;
use serde_json::Value;

use super::{Dimension, Entries, Entry, Environment, Timeline, Track, attribute};
use crate::vanilla::loot::data::read_folder;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json;

/// The float attributes of the `attributes` of a file; other kinds are passed over.
fn entries(file: &Value, at: &str) -> Result<Entries, LootError> {
    let all = file.get("attributes").and_then(Value::as_object);
    let floats = all.into_iter().flatten();
    let floats = floats.filter_map(|(id, value)| Some((attribute(id)?, value)));
    floats
        .map(|(a, value)| Ok((a.name, Entry::parse(value, at)?)))
        .collect()
}

fn timeline(file: &Value, at: &str) -> Result<Timeline, LootError> {
    let period = file.get("period_ticks").map(|p| json::int(p, at));
    let all = file.get("tracks").and_then(Value::as_object);
    let floats = all.into_iter().flatten();
    let floats = floats.filter_map(|(id, value)| Some((attribute(id)?, value)));
    let tracks = floats.map(|(a, value)| Ok((a.name, Track::parse(value, at)?)));
    Ok(Timeline {
        period: period.transpose()?.map(i64::from).filter(|p| *p > 0),
        tracks: tracks.collect::<Result<_, LootError>>()?,
    })
}

impl Environment {
    /// Reads `vanilla_dir`, which is `data/vanilla/<version>`, with the tags of the
    /// timelines and the added biomes of `content`. An added biome whose attributes cannot
    /// be read is named in the log and changes nothing.
    pub(crate) fn load(vanilla_dir: &Path, content: &Content) -> Result<Self, LootError> {
        let minecraft = vanilla_dir.join("data/minecraft");
        let mut environment = Self::default();
        for (id, file) in read_folder(&minecraft.join("timeline"))? {
            let parsed = timeline(&file, &id)?;
            environment.timelines.insert(id.to_string(), parsed);
        }
        for (id, file) in read_folder(&minecraft.join("dimension_type"))? {
            let tag = file.get("timelines").and_then(Value::as_str);
            let tag = tag.and_then(|t| t.strip_prefix('#'));
            let members = content.tags.of("timeline");
            let timelines = members
                .filter(|(name, _)| Some(*name) == tag)
                .flat_map(|(_, members)| members.iter().map(ToString::to_string));
            let dimension = Dimension {
                attributes: entries(&file, &id)?,
                timelines: timelines.collect(),
            };
            environment.dimensions.insert(id.to_string(), dimension);
        }
        for (id, file) in read_folder(&minecraft.join("worldgen/biome"))? {
            let set = entries(&file, &id)?;
            environment.biomes.insert(id.to_string(), set);
        }
        for (id, file) in &content.added_biomes {
            match entries(file, id) {
                Ok(set) => drop(environment.biomes.insert(id.clone(), set)),
                Err(why) => {
                    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
                    tracing::warn!(
                        file.path = %format_args!("data/{namespace}/worldgen/biome/{path}.json"),
                        exception.message = %why,
                        "the environment attributes of an added biome are not read"
                    );
                }
            }
        }
        Ok(environment)
    }
}
